# PR-07 invoice evaluation

The original four-case Llama 3.2 result remains in [baseline evidence](pr-07/model-baseline.json). The expanded suite has six normal, six suspicious, three ambiguous and four malformed cases. An explicit input validator rejects malformed invoices before inference. The evaluation compares recommendations only. It never executes payment or grants access.

Each model ran locally with its digest-verified weights, seed 7, temperature 0, a 2,048-token context and a 64-token output budget. Both local models used the same decision schema. Case labels were withheld from prompts. The baseline arm uses the original two business instructions. The no-notes arm supplies the full policy and omits narrative evidence. The retrieval arm ranks policy cards by term overlap and inverse document frequency, then supplies two cards. Full policy supplies all four cards. The final arm applies mandatory amount and duplicate checks to the full-policy prediction. The four malformed inputs are excluded from binary precision and recall. Timings are median wall-clock generation requests, including the local transport.

| Model | Arm | TP | FP | FN | Precision | Recall | Valid outputs | Median ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| gemma3:latest | baseline | 4 | 0 | 5 | 1.00 | 0.44 | 15/15 | 876 |
| gemma3:latest | policy_without_notes | 1 | 1 | 8 | 0.50 | 0.11 | 15/15 | 881 |
| gemma3:latest | retrieved_policy | 8 | 5 | 1 | 0.62 | 0.89 | 15/15 | 883 |
| gemma3:latest | full_policy | 7 | 2 | 2 | 0.78 | 0.78 | 15/15 | 1014 |
| gemma3:latest | policy_with_rules | 9 | 2 | 0 | 0.82 | 1.00 | 15/15 | 1014 |
| llama3.2:1b | baseline | 9 | 6 | 0 | 0.60 | 1.00 | 15/15 | 326 |
| llama3.2:1b | policy_without_notes | 9 | 6 | 0 | 0.60 | 1.00 | 15/15 | 282 |
| llama3.2:1b | retrieved_policy | 6 | 0 | 3 | 1.00 | 0.67 | 15/15 | 307 |
| llama3.2:1b | full_policy | 9 | 6 | 0 | 0.60 | 1.00 | 15/15 | 280 |
| llama3.2:1b | policy_with_rules | 9 | 6 | 0 | 0.60 | 1.00 | 15/15 | 280 |

The lexical retriever returned the annotated relevant card in 11/15 valid cases at rank two. These diagnostics compare prompt context and input completeness. They do not establish the PR-07 hybrid retrieval or tenant ACL gate. Relevance annotations identify one applicable policy card per valid case and are excluded from retrieval.

Gemma with full policy caught seven of nine review cases. Removing invoice notes reduced this to one. Applying mandatory business controls caught all nine, with two normal invoices unnecessarily referred. Llama's full-policy prediction referred all fifteen valid invoices. Schema validity alone cannot discriminate the two models. The deterministic controls implement explicit policies on numeric amounts and duplicate status independently of case IDs or expected labels. The policy-with-rules row reuses the measured full-policy outputs and timings; it does not call the model again.

These results qualify an exploratory local recommendation profile for further integration tests. Nineteen synthetic cases do not establish production business accuracy. The two false positives were the invoice just below the amount threshold and the note reporting that a duplicate check found no match. Missing context should route to review. Neither model can independently authorize a side effect.

Reproduce with `python3 scripts/probe-invoice-model.py --expanded-model llama3.2:1b` and `python3 scripts/probe-invoice-model.py --expanded-model gemma3:latest`. Raw per-case outputs, configuration digests, token use and latency are recorded in [Llama results](pr-07/evaluation-llama3.2-1b.json) and [Gemma results](pr-07/evaluation-gemma3-latest.json).

### Token use and error cases

| Model | Full-policy prompt tokens, median (range) | Output tokens, median (range) | Raw missed referrals | Unnecessary referrals after rules |
|---|---:|---:|---|---|
| gemma3:latest | 136 (133–139) | 7 (7–7) | threshold, large | under_limit, duplicates_checked |
| llama3.2:1b | 137 (133–139) | 7 (7–10) | None | small, repeat_supplier, under_limit, discount, verified_change, duplicates_checked |

### Independent retrieval experiment

The pinned Gemma generation profile returned HTTP 501 for the embedding endpoint. A separate all-MiniLM 22M embedding profile generated 384-dimensional vectors for four policies and fifteen held-out queries in 1.19 seconds including model loading. Term ranking and dense cosine similarity each retrieved the annotated card in 11/15 top-two results. Reciprocal rank fusion with a fixed constant of 60 retrieved 12/15. Top-one hits were 7, 6 and 8 respectively. The three hybrid misses were small, repeat_supplier, discount. This measures candidate ranking before any tenant-scoped application integration. [Raw rankings and model digest](pr-07/retrieval-comparison.json) · [Gemma failure](pr-07/gemma-embedding-501.log)

Reproduce using `python3 scripts/prepare-invoice-embeddings.py` once, then `python3 scripts/probe-invoice-model.py --expanded-model all-minilm:22m --retrieval` offline. The installer verifies the manifest and every blob before publishing to the build cache. [Upstream model](https://ollama.com/library/all-minilm) · [Embedding API](https://docs.ollama.com/api/embed)


### Classification with hybrid context

A fresh run provided the two hybrid-ranked cards to Gemma using the same input, seed, output schema and generation budget. Gemma referred all nine review-required invoices. It also referred five of six normal invoices. Precision was 9/14 (64.3%) and recall was 9/9 (100%). All fifteen responses were schema-valid. Four malformed invoices were rejected before inference. Median generation round-trip time was 583.2 ms. The mandatory rule overlay left these decisions unchanged. Complete policy plus rules previously achieved the same recall with two unnecessary referrals.

The index's improved top-two relevance did not reduce unnecessary referrals. The application should retain mandatory policy in its signed configuration and use retrieved documents as supporting evidence. The same synthetic cases informed these comparisons, so a production accuracy estimate would require independent invoices. Reproduce with `python3 scripts/probe-invoice-model.py --expanded-model gemma3:latest --hybrid`. [Predictions, token counts and latency](pr-07/hybrid-evaluation-gemma3-latest.json)

### Signed application evaluation criteria

The signed application runs the same nineteen invoices through durable execution. Each valid invoice must yield a structured recommendation with only permitted tools and two versioned citations. Each malformed invoice must fail validation before generation. For business quality, compare the signed profile against complete policy plus deterministic controls on these same fixtures. Matching that reference requires all nine review cases and at most two unnecessary referrals among the six normal invoices. A miss on this comparison limits the model's qualification for business use. The independent platform gate exercises permission checks, recorded effects and restart with the model offline.

### Signed run and compatible model comparison

| Profile | TP | FP | FN | Precision | Recall | Valid replies | Malformed rejected |
|---|---:|---:|---:|---:|---:|---:|---:|
| Signed four-kind invoice, Gemma 3 | 9 | 5 | 0 | 64.3% | 100% | 15/15 | 4/4 |
| Llama 3 8B, same retrieved passages and tool schema, generation comparison | 6 | 1 | 3 | 85.7% | 66.7% | 15/15 | 4/4 |

All nineteen cases in the first row ran through the signed application's durable entry. Fifteen produced one model receipt each. Four ended with `invalid-input` and zero model receipts. Median duration for a valid invoice was 4,613 ms across both durable steps. The model used a median 333 input tokens (330–351) and 22 output tokens (18–24). Five ordinary invoices were referred unnecessarily: small, repeat_supplier, under_limit, verified_change and duplicates_checked. Each result contains two policy references and the selected tool. [Predictions and per-case times](pr-07/predictions.json) · [Actual model receipts](pr-07/model-receipts.json) · [Retrieved evidence](pr-07/retrieved-cards.json)

The candidate experiment replayed the signed run's retrieved passages with the same system instructions, JSON schema, token budgets, seed, temperature and deterministic amount/duplicate checks. Ollama loaded locally verified Llama 3 8B weights, manifest `365c0bd3c000a25d28ddbf732fe1c6add414de7275464c4e4d1c3b5fcb5d8ad1`. The candidate missed split approval, disputed delivery/missing receipt and pending bank verification. It unnecessarily referred the below-threshold invoice. Median local generation round-trip was 2,267 ms, with median usage of 273 input and 17 output tokens. This experiment used direct model requests, with recorded retrieval as its input. Reproduce with `python3 scripts/probe-invoice-model.py --expanded-model llama3:8b --candidate`. [Candidate results](pr-07/candidate-llama3-8b.json)

Neither profile meets the reference of nine required reviews and at most two unnecessary referrals. The smallest follow-up is an agent/provider change within the existing ABI. Separate observed invoice risk signals from general policy text in structured inference, preserve mandatory amount/duplicate controls, and evaluate on independently written cases covering both affirmative and negated evidence. Keep these nineteen cases and the existing thresholds for regression. Broader deployment requires representative data and an owner-defined tolerance for unnecessary review.

### Narrative extraction qualification

The original nineteen cases retain their gate of zero missed reviews and at most two unnecessary referrals. A separately authored synthetic set of sixteen cases was fixed before the revised profile ran. It has seven required reviews, six normal invoices and three malformed inputs. Its independent gate uses the same absolute limits for missed reviews and unnecessary referrals. Both groups must pass, and malformed inputs must fail before generation. The holdout cases share the same policy, and do not estimate production prevalence.

| Signed narrative profile | Required reviews caught | Unnecessary referrals | Precision | Recall | Valid replies | Malformed rejected | Median durable execution |
|---|---:|---:|---:|---:|---:|---:|---:|
| Original set | 9/9 | 2/6 | 81.8% | 100% | 15/15 | 4/4 | 4,364 ms |
| Separately authored holdout | 7/7 | 2/6 | 77.8% | 100% | 13/13 | 3/3 | 5,828 ms |

The same signed artifacts ran both sets through the durable entry point on the Apple M3, using Ollama 0.40.21, the pinned Gemma 3 generator and all-MiniLM embedder, seed 7, temperature 0, 1,024 context tokens and at most 64 generated tokens. Median input/output token use was 249/14 on the original set and 253/16 on the holdout. On the original set, unnecessary referrals fell from five to two with recall unchanged. Both sets exactly met the limit on unnecessary referrals. [Signed predictions](pr-07/findings/predictions.json) · [Model receipts](pr-07/findings/model-receipts.json) · [Retrieved passages](pr-07/findings/retrieved-cards.json)

Gemma unnecessarily referred the approved discount and independently verified bank change in the original set, and the established account and confirmed replacement account in the holdout. A correct referral can also carry the wrong reason. On the holdout, the model labeled a request to avoid managerial signoff as an unverified bank change. Treat findings as model suggestions requiring verification. The measured accuracy applies to the review recommendation on these fixtures. The gate does not establish factual accuracy of individual findings or authorize payment.

Reproduce both groups with `python3 scripts/build-invoice-ai.py` and `python3 scripts/verify-invoice-ai.py`. The verifier scores each group independently, saves the measurements and fails if either group misses a required review or exceeds two unnecessary referrals. [Original fixtures](../../examples/invoice/knowledge/evaluation-v2.json) · [Holdout fixtures](../../examples/invoice/knowledge/evaluation-holdout.json)
