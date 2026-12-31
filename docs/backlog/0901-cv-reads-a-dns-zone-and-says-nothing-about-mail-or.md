# cv reads a DNS zone and says nothing about mail or certificate records

**Status:** claimed by cloud session funny-thompson, 2026-12-31

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, ConfigVet 4). The owner's
word was to fix what the review found in its order; this one is filed, not built, because each record's rule wants its
requirement read.

**What happens.** `cv live` already reads the Cloudflare zone. It does not look at SPF, DMARC, DKIM, CAA, or DNSSEC,
which is where a small app's mail is spoofed from.

**What to do.** Rules over the records already read; no new host. Small to medium.
