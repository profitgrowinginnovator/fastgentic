# A survey changes the price

Sarah's buyer firm has a £625,000 offer on file for fictional 18 Willow Avenue. Its evidence records a £500,000 mortgage, £100,000 of savings and a £25,000 gift. The survey leads to a £615,000 proposal. Can the firm carry the old confirmations forward?

Use the v0.3.0 candidate CLI bundle with the `buyerfunding` template. Start the private local workspace in one terminal:

```sh
fastgentic init willow --example buyerfunding
cd willow
fastgentic build application.json -o application.wasm
fastgentic run application.wasm --profile local
```

In a second terminal, from the directory containing `willow`:

```sh
cd willow
fastgentic invoke buyerfunding.settlement_calculate --input input.json
fastgentic invoke buyerfunding.offer_propose_revision --input proposal.json
fastgentic invoke buyerfunding.settlement_calculate --input revised.json
```

For revision 1, `balance_pence` is zero. Revision 2 is a proposal. Its balance is 61,500,000 pence and its funding status is `requires_confirmation`. Each confirmation belongs to a particular case and price revision. Running the proposal command again returns the same revision. Stop and restart the service in the same directory to read both versions. A new project directory gives you a fresh fixture.

| Public operation | Required input | Result |
| --- | --- | --- |
| `buyerfunding.offer_propose_revision` | Case ID, accepted base revision, proposed price in integer pence | A single proposed revision. A different price against the same base, a stale base, or an unknown case fails. The accepted offer remains authoritative. |
| `buyerfunding.settlement_calculate` | Case ID and exact revision | Price, status, revision-specific confirmed funds, signed balance and funding status. An unknown revision fails. |

The template also exports review_requirement and buyer_readiness. They report named evidence requirements and the number of outstanding checks for a revision. Staff-only clearance and funding confirmations require the restricted firm profile. The [multi-firm walkthrough](../README.md) exercises consent through simulated registration. All data is synthetic.

The signed integration check uses Node 24 and a matching CLI on PATH. Run `node examples/house-buying/buyerfunding/check.mjs` from the checkout. It creates and removes its own project.
