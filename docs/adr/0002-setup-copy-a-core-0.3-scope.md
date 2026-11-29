# 0002 — Setup copy A and reduced core 0.3 scope

Status: accepted (owner, 2026-11-29)

Supersedes ADR 0001's option-5 implementation scope. The budget review request
below is not approval to change the previously selected 320 MiB to 256 MiB.

Owner decision passages (verbatim):

```text
OWNER 2026-11-29: 'setup copy A'. tmats copies setup text into its own budget (tmats-side; this amends tmats ADR-0036 for setup text only). Core 0.3 SHRINKS to:
(1) the migration to irig106-types 0.2 (breaking);
(2) the protected reader reserve (option 2), so the ordered reader always progresses for any future zero-copy holder.
Per-holder ceilings (option 5) are NOT needed now; keep them as a documented future option. The default B = 320 MiB from 'memory A': re-justify it under the reduced scope, or propose keeping 256 MiB with the reserve, with numbers, and flag it for the owner.
```

```text
types 0.2.0 is being released now; start the migration after it's verified on crates.io.
```
