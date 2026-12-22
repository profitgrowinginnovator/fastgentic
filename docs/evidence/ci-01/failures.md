# Failure ledger

Each link opens the run, including job attempts. [Jobs](jobs.tsv) gives the
job IDs. Classes identify the failing boundary from step results, filtered
diagnostics and check annotations. **Provisional** marks an ambiguous root
cause. Investigate those before retrying. A test classification does not
justify relaxing an assertion. Operator stops and unclear cancellations
have their own disposition. A cancelled workflow can contain failed jobs.

## All main Publish Fastgentic runs

| Run | Final | Class and evidence |
|---|---|---|
| [48096693356](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48096693356) | Failed | Product. Four packaged Travel failures on Windows and macOS. Apple OpenSSL rejected the raw input option. |
| [48097968513](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48097968513) | Failed | Product and capacity. Three packaged Travel failures, Apple Silicon unassigned. |
| [48099765996](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48099765996) | Failed | Product. Four native Travel failures, including Apple OpenSSL incompatibility. |
| [48128533815](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48128533815) | Failed | Product. Four native Travel failures, including Apple OpenSSL incompatibility. |
| [48130045568](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48130045568) | Failed | Product. Same native boundary failed on four targets. Windows root cause remains provisional. |
| [48171688871](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48171688871) | Cancelled | Operator stop during build, no failed job. |
| [48178258509](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48178258509) | Failed | Publication. Six-asset signing step exited 2. Cause inside signer unresolved. |
| [48334937691](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48334937691) | Failed | Capacity. Apple Silicon build never acquired a hosted runner. |
| [48353264969](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48353264969) | Failed | Test, provisional. Six source-diff checks rejected engine inputs during packaging. Inspect the pinned input boundary before changing the check. |
| [48362288104](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48362288104) | Failed | Test and capacity. Five source-diff failures plus unassigned Apple Silicon. See subsequent input separation in 20c04d4. |
| [48429075085](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48429075085) | Failed | Publication. Six-asset signing step exited 2. |
| [48822457686](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48822457686) | Cancelled | No failed job. No positive unassigned wait, attribution unresolved. |
| [48887329625](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48887329625) | Cancelled | Product. Travel build could not match a source registry by digest. Operator cancelled waiting production job. |
| [48898237193](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48898237193) | Cancelled | Test, provisional. Browser text lookup timed out at 150s. Production wait cancelled. |
| [48909247359](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48909247359) | Cancelled | Product, provisional. Travel website readiness failed. Production wait cancelled. |
| [48926933410](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48926933410) | Cancelled | Publication. Immutable demo signing and append failed. Production wait cancelled. |
| [48952765585](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48952765585) | Cancelled | Product. Missing conveyancing source path during fresh demo generation. Production wait cancelled. |
| [48958942722](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48958942722) | Cancelled | Operator cancelled pending production job. No failed job. |
| [48963740519](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48963740519) | Failed | Test, provisional. Browser journey failed a strict equality assertion. |
| [49038812321](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/49038812321) | Cancelled | Infrastructure. Isolated house runner lost contact on attempt 1. Attempt 2 failed public CLI preparation, cause unresolved. Production waits cancelled on both attempts. |
| [49059584738](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/49059584738) | Cancelled | Infrastructure. Offline packaging trace could not find distribution helper. See cd8703c. |
| [49064062964](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/49064062964) | Failed | Infrastructure then publication. Attempt 1 hit a CLI rate limit. Attempt 2 failed preview Binstall and registry authentication. |
| [49071797535](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/49071797535) | Failed | Operator stop during attempt 1. Publication failed at registry authentication on attempt 2 and HTTP 403 on attempt 3. |
| [49110566346](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/49110566346) | Green | Existing version verification, publish skipped. |
| [49147562569](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/49147562569) | Green | Existing version verification, publish skipped. |
| [49187310014](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/49187310014) | Cancelled | Test. Travel browser failed before the response observation fix in 8c96809. Production wait cancelled. |
| [49195391204](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/49195391204) | Green | Publish succeeded on attempt 1. |
| [50502857013](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50502857013) | Failed | Product and infrastructure, provisional. Canonical WASM rebuild failed and isolated VM operation exited 7. Private diagnostic details excluded. |
| [50525763185](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50525763185) | Failed | Test, provisional. Conveyancing intake click timed out at 150s. |
| [50771000221](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50771000221) | Cancelled | Operator stopped unassigned production and house jobs after more than eight hours. No failed job. |
| [50846048715](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50846048715) | Cancelled | Product, provisional. Fresh demo workspace preparation failed. Production wait cancelled. |
| [50870278865](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50870278865) | Failed | Product and capacity. Four factory readiness failures and an unassigned Apple Silicon build. See provider repair in PR 85. |
| [50895475502](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50895475502) | Green | Infrastructure, provisional. House journey hit a read-only database, then public CLI hit a rate limit. Publish succeeded on attempt 3. |

## Other failures and recovered attempts in the latest 100

| Run | Disposition |
|---|---|
| [50846048647](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50846048647) | Capacity. Public CLI could not acquire hosted macOS. |
| [50870279044](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50870279044) | Test. README JSON excerpt diverged from linked definitions. |
| [51008519760](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51008519760) | Publication. Existing version rejected changed product inputs. Correct guard, new release decision required. |
| [51019127949](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51019127949) | Capacity. Apple Silicon installer could not acquire a runner. |
| [50830922661](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50830922661) | Capacity. iOS expired unassigned, recovered on attempt 2. |
| [51008971195](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51008971195) | Capacity. Apple Silicon engines expired twice, recovered on attempt 3. |
| [51021339559](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51021339559) | Capacity. Apple Silicon Model SDK expired on attempt 1. Run open at snapshot, job passed on attempt 2. |
| [51021574723](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51021574723) | Capacity. Installer catalogue expired on attempt 1. Run open at snapshot. |

The remaining five recent cancellations outside main publication had no
failed jobs. These were 50888922633, 50888922745, 51008462136, 51008462172
and 51019110591. Supersession is possible, but the outcome alone does
not identify its initiator. No automatic retry is indicated by this ledger.
