# Methods from research papers

Each method is listed as **used**, **tested and kept**, or **tested and rejected**. A method is kept only if it beats the model without it on later data (time split), with a 95 % bootstrap interval below 0. Since 12 Dec that interval is Bonferroni-corrected.

## Training rules (all models)

| Method | Source | Status |
|---|---|---|
| Log-loss (proper scoring rule) | Gneiting & Raftery, JASA 2007 | Used |
| Gradient-boosted trees | Friedman, Ann. Stat. 2001 | Used (ML-1, ML-2) |
| Rare-event subsampling + prior correction | King & Zeng, Political Analysis 2001 | Used (ML-1, 1/100, shift ln 100) |
| Platt calibration | Platt 1999 | Used |
| Isotonic calibration | Zadrozny & Elkan 2002 | Built (`calib.rs`) |
| Time split, no shuffling; walk-forward | Bergmeir & Benítez 2012 | Used |
| Purging around cuts | López de Prado, *Advances in Financial ML* 2018 | Used (1 h ML-1, 3 h ML-2) |
| Leak check (shuffled labels) | Kaufman et al., ACM TKDD 2012 | Used |
| Bootstrap by sender (cluster bootstrap) | Efron & Tibshirani 1993 | Used |
| Final holdout used once | Dwork et al., Science 2015 | Used since 12 Dec |
| Multiple-testing correction | Dunn 1961 (Bonferroni) | Used since 12 Dec |
| Drift monitoring (PSI) | Breck et al., "ML Test Score", IEEE BigData 2017 | Used since 12 Dec |
| Recency weighting | Gama et al., ACM CSUR 2014 | Tested: not significant (τ 48 h PR-AUC 0.257, interval crosses 0) |
| Drop likely-wrong labels | Frénay & Verleysen, IEEE TNNLS 2014 | Tested: no gain |
| Cost-sensitive (weight = \|return\|) | Elkan, IJCAI 2001; Bahnsen et al. 2015 | Added to ML-2 A/B on 12 Dec; see RESULTS.md |
| Isolation Forest anomaly score | Liu, Ting & Zhou, ICDM 2008 | Kept as an ML-1 extra feature |

## Feature groups for ML-1 (`intel/src/bin/featlab.rs`)

Run 2 used 5,066 rows, base AUC 0.928, leak check 0.500.

| Group | Idea / source | Result |
|---|---|---|
| R1 Burstiness | Goh & Barabási, EPL 2008 | Rejected (no gain) |
| R2 Hawkes self-excitation | Hawkes 1971; Bacry et al. 2015 | **Kept** (won on newest slice) |
| R3 Timing moments + receive→send delay | Inter-event time statistics | **Kept** |
| R4 Empirical Bayes rates | Efron 2010 | Won in run 1, not run 2 → dropped |
| R5 Benford first digit | Benford 1938; Nigrini 2012 | Rejected |
| R6 Daily rhythm | Circadian activity profiles | Rejected |
| R7 Adamic–Adar / Resource Allocation | Adamic & Adar 2003; Zhou et al. 2009 | Rejected (exactly zero effect) |
| R8 Entropy / Gini of amounts | Shannon 1948; Gini | Rejected (hurt) |
| R9 Katz index | Katz 1953 | Rejected (exactly zero effect) |
| R10 Sender age, active hours, balance | Wallet profiling | **Kept** |
| R11 Upstream funding depth | Graph tracing | Rejected |
| R12 Recipient activity | Wallet profiling | **Kept** |

**Why most groups failed.**
- History covers only about 7 hours (see OPEN_PROBLEMS.md, item 1). Features that need days of history cannot work yet.
- Every win came from the newest time slice only. Slices 1 and 2 changed by +0.00000.

## Why two models (ML-1 and ML-2), not one

They answer different questions with different data:
- **ML-1** runs on millions of transfers and asks "will a coin appear?". Its label is known within minutes.
- **ML-2** runs only on the few hundred coins that did appear and asks "would our trade make money?". It needs the sender's coin history from Helius, which is too slow to fetch for every transfer.

A single model would have to wait for Helius on every transfer, and its rare profit label would be drowned by millions of no-coin rows.
