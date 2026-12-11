# mlrise — P(coin rises >= 2x with real liquidity), known before birth

data: 132 unique fundings, one per funding transfer (38 rose = base rate 28.8 %), 121 creators; features = creator's last clean funding (27)

(a) grouped 5-fold by creator x 20 shuffles (never-seen creators): AUC median 0.831 (min 0.748, max 0.861); top-20 % precision 71.9 % (CI 53.0-85.2 %, per shuffle n 27) vs base 28.8 %
(b) time split (train oldest 70 %, test newest 40 coins, 18 rose): AUC 0.790; top-20 % precision 7/8; l2 0.1
(c) label-shuffle control: AUC 0.515 (must be ~0.5)
(d) never-seen creators: top 20 % by score -> median liquid peak 2.67x, max 8.9x, >= 2x 16/26; rest -> median 1.03x, >= 2x 22/106

verdict: signal on never-seen creators (still small data: re-check on new days)

---

# mlrise — P(coin rises >= 3x with real liquidity), known before birth

data: 132 unique fundings, one per funding transfer (21 rose = base rate 15.9 %), 121 creators; features = creator's last clean funding (27)

(a) grouped 5-fold by creator x 20 shuffles (never-seen creators): AUC median 0.940 (min 0.858, max 0.967); top-20 % precision 63.3 % (CI 44.6-78.8 %, per shuffle n 27) vs base 15.9 %
(b) time split (train oldest 70 %, test newest 40 coins, 12 rose): AUC 0.881; top-20 % precision 7/8; l2 1
(c) label-shuffle control: AUC 0.532 (must be ~0.5)
(d) never-seen creators: top 20 % by score -> median liquid peak 3.94x, max 26.3x, >= 3x 15/26; rest -> median 1.02x, >= 3x 6/106

verdict: TOO FEW positives (< 30): no accuracy claim

---

# mlrise — P(coin rises >= 5x with real liquidity), known before birth

data: 132 unique fundings, one per funding transfer (11 rose = base rate 8.3 %), 121 creators; features = creator's last clean funding (27)

(a) grouped 5-fold by creator x 20 shuffles (never-seen creators): AUC median 0.795 (min 0.665, max 0.875); top-20 % precision 25.2 % (CI 12.6-43.9 %, per shuffle n 27) vs base 8.3 %
(b) time split (train oldest 70 %, test newest 40 coins, 7 rose): AUC 0.775; top-20 % precision 4/8; l2 0.01
(c) label-shuffle control: AUC 0.389 (must be ~0.5)
(d) never-seen creators: top 20 % by score -> median liquid peak 2.85x, max 8.9x, >= 5x 6/26; rest -> median 1.03x, >= 5x 5/106

verdict: TOO FEW positives (< 30): no accuracy claim

---

# mlrise — P(coin rises >= 10x with real liquidity), known before birth

data: 132 unique fundings, one per funding transfer (1 rose = base rate 0.8 %), 121 creators; features = creator's last clean funding (27)

(a) grouped 5-fold by creator x 20 shuffles (never-seen creators): AUC median 0.389 (min 0.321, max 0.435); top-20 % precision 0.0 % (CI 0.0-12.5 %, per shuffle n 27) vs base 0.8 %
(b) time split (train oldest 70 %, test newest 40 coins, 0 rose): AUC NaN; top-20 % precision 0/8; l2 0.01
(c) label-shuffle control: AUC 0.519 (must be ~0.5)
(d) never-seen creators: top 20 % by score -> median liquid peak 1.07x, max 8.9x, >= 10x 0/26; rest -> median 1.08x, >= 10x 1/106

verdict: TOO FEW positives (< 30): no accuracy claim

---

