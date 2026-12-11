# Live link: funding -> CREATE (REAL capture, recv_ms >= 1795993525000, first transfer 1795993525658)

- creates 320; with a captured SOL transfer into the payer before the create: 59 (18.4 %)
- funding amount bands [("0.05-0.5", 7), ("0.5-20", 25), ("<0.05", 25), (">20", 2)]
- secs funding->create (slots*0.4): p25 8.0 p50 238.4 p75 574.8
- funders funding >= 2 creators in this window: 7 (of 47 distinct)
- top-level 0.5-20 SOL transfers 9069; followed by a create of the recipient 25 (0.276 %)

rows: data/intel/live/link_rows.tsv (create sig, payer, funder, lamports, top_level, fund slot, create slot, secs)
