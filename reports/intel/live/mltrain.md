# mltrain p_create (1796972557)

- data: 583 positives / 1761 negatives (neg weight 100); time split train 1640 / test 704 rows
- TEST (newest 30 %): 176 positives; AUC 0.850; log-loss 0.0178 vs constant prior 0.0223 (+20.0 %); top-10: 10 positives, prior-corrected precision 1.000; top-100: 85 positives, prior-corrected precision 0.054; 
- FUNDER-DISJOINT test: 102 positives; AUC 0.839; log-loss 0.0137 vs 0.0170; top-10: 10 positives, prior-corrected precision 1.000; top-100: 65 positives, prior-corrected precision 0.018; 
- verdict: PASS (CURRENT updated)
- strongest features: net_recip_launches_before +0.90, log_cu_price +0.51, net_funder_own_launches +0.48, round_001 +0.42, log_fam_creators +0.32, net_funder_closed_coins -0.29, log_b_pre -0.28, log_a_since_prev +0.26
- model file data/intel/models/p_create_1796972557.txt

## How the model learns (weighted log-loss; lower is better)

| step | train loss | held-out test loss |
|--:|--:|--:|
| 0 | 0.69315 | 0.69315 |
| 50 | 0.04839 | 0.05099 |
| 100 | 0.03019 | 0.03203 |
| 500 | 0.01780 | 0.01918 |
| 1000 | 0.01681 | 0.01819 |
| 1500 | 0.01656 | 0.01797 |
| 2000 | 0.01647 | 0.01790 |
| 2500 | 0.01642 | 0.01787 |
| 3000 | 0.01639 | 0.01785 |
| 3500 | 0.01638 | 0.01784 |
| 4000 | 0.01637 | 0.01784 |
| 4500 | 0.01636 | 0.01783 |
| 5000 | 0.01636 | 0.01783 |

- steps 5000 chosen by early stopping on the newest 20 % of TRAIN (validation loss 0.01205; max 5000); test not used for it

- train loss went down: true; constant-prior test loss 0.02228
- leakage control: same fit on shuffled labels, mean test AUC of 5 seeds = 0.448 (must be 0.5 ± 0.1): PASS
- champion / challenger on the same test rows: old CURRENT data/intel/models/p_create_1796104230.txt AUC 0.846 log-loss 0.01786 vs new AUC 0.850 log-loss 0.01783 -> new is not worse
- tree model (GBDT): validation log-loss 0.00931 (logistic 0.01205); TEST AUC 0.934, log-loss 0.01524; top-10: 10 positives, prior-corrected precision 1.000; top-100: 92 positives, prior-corrected precision 0.103; -> NOT USED: AUC > 0.9, a person must confirm there is no leakage (file data/intel/models/p_create_gbdt_1796972557.txt)
- label horizon 1 h; dataset report reports/intel/clean/c5_dataset_latest.md
