# Open problems and unfinished work (12 Dec 2026)

Listed from most to least important. Each item gives the problem, why it matters, and what is planned.

## A. Data

1. **Too little history (the main root cause, see RESULTS §8).**
   - In 14 days the gRPC capture ran only 23.8 h in total, in 13 pieces (longest 11.6 h).
   - Training data covers only about 1.5 days: 30 Nov and 11 Dec.
   - ML-1 gets better with more data (AUC 0.889 → 0.923 when the training rows double); ML-2 does not yet.
   - `xfer_index` (the transfer history used by the research features) covers only 11 Dec 09:20–16:00 UTC, so only 2,193 of 5,066 ML-1 rows have any sender history.
   - Most research features can therefore only be judged on the newest slice.
   - **Plan:** keep capturing. Re-test every feature group when ≥ 3 days exist; the full code is kept in a backup of `featlab.rs`.
2. **The gRPC subscription must be renewed before 12 Dec.** If it lapses, capture stops and every stage stops getting new data.
3. **Older PC data (28–30 Nov) is not merged.** It lives in a separate DuckDB on the owner's PC.
4. **4,010 rows in `funding_pos_v2` have no time.** They are quarantined, not used.
5. **About 1 minute of double capture (11 Dec, ~16:55 UTC).** The watchdog started a second capture by mistake.
   - Effect: 48 duplicate negative rows. The dataset builder removes them by key (sig, from, to, lamports).
   - The watchdog bug is fixed.
6. **No minimum SOL and no dropping started only on 11 Dec.** Models trained before that never saw the small transfers. ML-1 must be retrained after about 6 h of new data, with an A/B test on whether to also merge the old dropped positives (leakage risk).

## B. Algorithm 2 (Helius trace)

7. **Slow.**
   - Two Helius keys give about 5–6 calls/s. One sender needs about 43 calls, so the speed is about 7.6 senders/min.
   - About 2,750 creator-funding senders are still untraced. ETA is about 12 h.
   - **Fix:** add more keys as `HELIUS_RPC_URL_3` ... `_9` in `.rpc.env` (the code already supports them), or a paid plan.
8. **Only about 27 % of coins have a sender track record.** Many senders are one-time middle wallets; their history is in the parent wallet. 758 of 1,560 parents had never been traced because they waited behind the other lanes; since 12 Dec untraced parents take the first third of every round, and closed coins are reused instead of fetched again. Coverage still grows only as fast as item 7 allows.
9. **`peak_s` and `rug_s` (seconds to ATH, seconds to rug) are collected but not yet ML-2 features.** Only 16 coins had them at the last check. They will be wired in and A/B tested once there are enough.
10. **Dev token transfers are not traced.** The owner wants to know whether the dev moves tokens to other wallets after the create. This is not built yet; it needs Helius token-transfer calls.

## C. ML-1

11. **The latest retrain did not beat the installed model**: log-loss 0.01397 vs 0.01298, so it was not installed. The installed model is from 11 Dec (`p_create_gbdt_1797004932.txt`).
12. **Live precision is low at low thresholds.** p ≥ 0.05 is right 3.9 % of the time (1 h horizon). p ≥ 0.3 is right 17.7 % (49.5 % within 24 h). The median warning comes only about 4 min before the create.
13. **Research features are not installed.** Only R2 (Hawkes), R3 (timing), R10 (sender age/activity) and R12 (recipient activity) helped, and only on the newest slice. See [RESEARCH.md](RESEARCH.md).

## D. ML-2

14. **ML-2 is not good enough to install** (stays at coin-flip in the learning curve).
    - 97 % of the total profit comes from the top 5 % of coins; without them the mean is +0.4 %. A model must find about 42 big winners in 849 rows.
    - Until an ML-2 passes, RAM holds every wallet that passes ML-1 (buy-all, owner 12 Dec).
    - It was trained on 600 coins (192 profitable): AUC 0.543, about coin-flip.
    - No buy threshold made money on validation.
    - Buying everything gave +9.6 % mean, but the 95 % interval [−0.7 %, +21.1 %] includes 0.
15. **The RAM guard rejects the wrong coins.**
    - Coins rejected for "old trades lose on average" made +58.5 % (n = 15, interval [−33.5, +150.5]).
    - Coins passed made +5.2 %.
    - Too few coins to conclude at that time. Since `autotune` confirmed the rule (≥ 5 old trades averaging ≤ 0 %) on newer data, the guard is active (blocking); it is re-checked every 30 min.
16. **The label depends on take-profit and exit settings, and that tuning is postponed** (owner's decision).

## E. Process (industry SOP)

The 5 gaps found in the SOP audit were fixed on 12 Dec:
- final holdout used once;
- Bonferroni correction;
- duplicate check;
- profit-weighted ML-2 candidate;
- PSI drift alarm.

Still open:

17. **No real execution path.** Algorithm 4 is simulation only, by design, until the models pass the gates.
18. **The final holdout is small** (15 % of 1.5 days). It catches large mistakes, not small ones.
19. **Single machine.** If the VPS dies, everything stops; there is no second capture or failover.
20. **Secrets hygiene.** One Helius key and one GitHub token were shown in chat or screenshots. Both should be rotated.
