//! Types 0.2 identity and independent primary-header observations; no payload trust.
use irig106_core::*;
use std::{
    io::Cursor,
    time::{Duration, Instant},
};

#[path = "support/watchdog.rs"]
mod support;
fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(5)
}
fn frame() -> Vec<u8> {
    // Channel 4321, P=52, DATA=9, version A5, sequence D7, flags FF, type F9;
    // RTC 060504030201; independent primary word-sum = 0C30.
    let mut bytes = vec![
        0x25, 0xeb, 0x21, 0x43, 0x34, 0, 0, 0, 9, 0, 0, 0, 0xa5, 0xd7, 0xff, 0xf9, 1, 2, 3, 4, 5,
        6, 0x30, 0x0c,
    ];
    bytes.extend(1..=10);
    bytes.extend([55, 0]); // Secondary byte sum 55.
    bytes.extend([0x10, 0x21, 0x32, 0x43, 0x54, 0x65, 0x76, 0x87, 0x98]);
    bytes.extend([0xca, 0xfe, 0xab]); // Filler; stored data sum deliberately differs.
    bytes.extend([0; 4]);
    assert_eq!(bytes.len(), 52);
    bytes
}
fn check(f: PacketFacts, offset: u64) {
    // Both annotations must resolve to the same published types 0.2 identities.
    let shared: irig106_types::PacketFacts = f;
    let rtc: irig106_types::Rtc = f.rtc();
    assert_eq!(shared.byte_offset(), offset);
    assert_eq!(rtc, Rtc::from_raw(0x0605_0403_0201));
    assert_eq!(
        (f.packet_length(), f.data_length(), f.channel_id()),
        (52, 9, 0x4321)
    );
    assert_eq!(
        (
            f.data_type(),
            f.data_type_version(),
            f.sequence(),
            f.flags()
        ),
        (0xf9, 0xa5, 0xd7, 0xff)
    );
    assert!(f.known_data_type().is_none());
    assert!(f.has_secondary_header());
}
#[test]
fn whole_capture_and_coalesced_facts_share_types_without_changing_data() {
    support::watchdog(Duration::from_secs(5), capture_whole_case);
}
fn capture_whole_case() {
    let input = [vec![0x55; 19], frame()].concat();
    let pool = BlockPool::with_defaults().unwrap();
    let mut buf = PacketBuf::new(pool.clone()).unwrap();
    let mut whole =
        WholePacketReader::stream(Cursor::new(input.clone()), WholePolicy::new(), pool).unwrap();
    assert!(matches!(
        whole.next_packet_into(&mut buf, deadline()).unwrap(),
        Some(WholeEvent::Packet)
    ));
    let bytes = buf.contiguous().unwrap();
    let ptr = bytes.as_ptr();
    let credits = buf.credits();
    assert_eq!((credits.frame_bytes, credits.data_bytes), (52, 9));
    assert_eq!(credits.pinned_capacity_bytes, BLOCK_BYTES);
    assert_eq!(credits.lease_bytes, std::mem::size_of::<PooledBlock>());
    assert!(credits.workspace_bytes >= std::mem::size_of::<PacketBuf>());
    assert_eq!(
        credits.charged_bytes,
        credits.pinned_capacity_bytes + credits.lease_bytes + credits.workspace_bytes
    );
    let f = buf.info().unwrap().packet_facts();
    check(f, 19);
    assert_eq!(buf.contiguous().unwrap().as_ptr(), ptr);
    assert_eq!(buf.contiguous().unwrap(), frame());
    assert!(matches!(
        buf.info().unwrap().ranges.data_checksum,
        DataChecksumState::Mismatch { .. }
    ));
    let copy = buf.coalesce_until(deadline()).unwrap();
    let copied = copy.credits();
    assert_eq!((copied.frame_bytes, copied.data_bytes), (52, 9));
    assert_eq!(copied.pinned_capacity_bytes, 52);
    assert_eq!(copied.lease_bytes, std::mem::size_of::<CoalescedPacket>());
    assert_eq!(copied.workspace_bytes, 0);
    assert_eq!(copied.charged_bytes, copy.evidence().charged_bytes);
    buf.clear();
    assert_eq!(
        (
            buf.credits().frame_bytes,
            buf.credits().data_bytes,
            buf.credits().pinned_capacity_bytes
        ),
        (0, 0, 0)
    );
    assert_eq!(buf.credits().workspace_bytes, credits.workspace_bytes);
    assert_eq!(copy.info().packet_facts(), f); // Same packet, not another inventory observation.
    let mut capture = PacketReader::new(
        Cursor::new(input),
        ReaderLimits::new().with_capture_bytes(2),
    )
    .unwrap();
    let Some(Event::Packet(packet)) = capture.next_packet(|_| 2).unwrap() else {
        panic!("complete frame")
    };
    assert_eq!(packet.body_prefix, [0x10, 0x21]);
    let ptr = packet.body_prefix.as_ptr();
    check(packet.packet_facts(), 19);
    assert_eq!(packet.packet_facts(), f); // Declared DATA=9 despite captured prefix=2.
    assert_eq!(packet.body_prefix.as_ptr(), ptr);
    assert_eq!(packet.ranges.data_checksum, DataChecksumState::NotChecked);
}
#[test]
fn every_raw_flag_and_named_or_unknown_type_survives_adapter() {
    support::watchdog(Duration::from_secs(15), flag_matrix_case);
}
fn flag_matrix_case() {
    for flags in 0..=255u8 {
        let mut bytes = frame();
        bytes[14] = flags;
        let data_type = match flags % 4 {
            0 => 1,
            1 => 0x11,
            2 => 0x12,
            _ => 0xe7,
        };
        bytes[15] = data_type;
        let sum: u32 = bytes[..22]
            .chunks_exact(2)
            .map(|w| u16::from_le_bytes([w[0], w[1]]) as u32)
            .sum();
        bytes[22..24].copy_from_slice(&(sum as u16).to_le_bytes());
        let pool = BlockPool::new(2 * 1024 * 1024).unwrap();
        let mut buf = PacketBuf::new(pool.clone()).unwrap();
        let mut r = WholePacketReader::stream(
            Cursor::new(bytes),
            WholePolicy::new().with_read_ahead_bytes(24),
            pool,
        )
        .unwrap();
        r.next_packet_into(&mut buf, deadline()).unwrap();
        let f: irig106_types::PacketFacts = buf.info().unwrap().packet_facts();
        assert_eq!(
            (
                f.flags(),
                f.data_type(),
                f.sequence(),
                f.data_type_version()
            ),
            (flags, data_type, 0xd7, 0xa5)
        );
        assert_eq!(f.has_secondary_header(), flags & 0x80 != 0);
        assert_eq!(f.known_data_type().is_some(), data_type != 0xe7);
        assert_eq!(f.byte_offset(), 0); // This is byte provenance, not a session-start claim.
    }
}
