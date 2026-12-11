# Goals G1-G10 — measured 2026-11-30 (run at 1796019561422, program `goals`)

All numbers from stored real data; day = local (UTC+7) 2026-11-30.

| # | Metric | Now | Target | Status |
|---|---|---|---|---|
| G1 | clean data | OPEN history coins 13/16; duplicate funding_pos_v2 rows 2635; known bugs K1-K15 open (S1-S6); rerun hash not measured | 0 bugs, 0 dup, 100 % OPEN rechecked | NOT MET |
| G2 | creator fundings KEEP/HOLD (finished capture runs today, summed) | 850/4452 = 0.191 [95 % CI 0.180, 0.203] (above_max 102, active_recipient 174, below_min 3187, busy_sender 98, keep 850, program_flow 10, return_flow 31) | ≥ 0.70 | NOT MET |
| G3 | CREATEs today whose creator had a profile at birth (own earlier launch in store or family link) | 5597/8751 = 0.640 [95 % CI 0.629, 0.650] (own 5008, family 1253) | ≥ 0.60 | MET (1 day) |
| G4 | traced funders/min vs arriving/min | traced 33.2 vs arriving 96.3; oldest queue age not logged yet | traced ≥ arriving (priority items); oldest < 10 min | NOT MET |
| G5 | WATCH recipients that create ≤ 60 min (all stored days) | WATCH 0/116 = 0.000 [95 % CI 0.000, 0.032]; base 8/905 = 0.009 [95 % CI 0.004, 0.017] (base UB 0.017) | LB ≥ 0.30 and ≥ 3 × base | NOT MET |
| G6 | bad share of SKIP-family coins | not measurable yet (no SKIP verdict exists before S4) | LB > base UB | - |
| G7 | p_create precision top 100 (newest 30 % test, prior-corrected) | TEST (newest 30 %): 216 positives; AUC 0.719; log-loss 0.0364 vs constant prior 0.0404 (+9.9 %); top-10: 10 positives, prior-corrected precision 1.000; top-100: 87 positives, prior-corrected precision 0.063;  | ≥ 0.20 and beats champion | NOT MET (no champion/challenger yet) |
| G8 | realistic good rate of WATCH-family coins | not measurable yet (no realistic 'good' label before S8; 30 Nov peek: ATH ≥ 2x 11/205, ATH-only label) | LB > base UB (≥ 100 good coins) | - |
| G9 | gRPC lag (per-minute samples today) | n 368 p50 3 s, p95 222 s, max 731 s; reader queue max 57; RAM lookup not measured | p95 ≤ 5 s; lookup < 1 ms | NOT MET |
| G10 | best named segment precision | not measurable yet (segments defined in S9) | ≥ 0.90 with n and CI | - |
