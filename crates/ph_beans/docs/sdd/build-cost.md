# The build cost of a pipeline: what was measured

Status: **a record, and a plan of which item 1 is done.** A series of changes made `ph_beans` cheaper to build and was then taken back whole by the owner's decision: several of them were written beside a descriptor, and the code as a whole no longer followed one approach. The code is again as it was before the series (commit `dc755d9`). This file keeps what the series found, so that a second attempt starts from the numbers and goes through the descriptors.

## The owner's rule for the second attempt

Every walk, status and fact goes through the common descriptor. An impl written for one type, one state of a list or one carrier, beside the descriptor that describes it, is not accepted for a faster build. Statuses stay on descriptors. A change says first which descriptor it reads.

## How it was measured

Instructions of `rustc` (median of five runs, hyperfine), on generated files of 100 modules, per module or per call; `-Znext-solver=globally` on the pinned 1.100.0 unless the old solver is named. A step is measured as the difference between two files. A whole module is split into its steps, its `.build()` and the proof of `Tick`. The scripts and the patches of every change are in the shared notes folder of the sessions (`tree-vs-flat-cost/opt/`).

## What the compiler does

These hold whatever the library looks like.

- **Cost is the number of trait goals and projections.** About 0.15M to 0.25M each inside a `setup`. 85% of a step is type checking of the body; half of a step is the solver normalizing the associated types in the where-clauses of an impl as it adds them as goals. How a projection is spelled (in the clause, or bound to an impl parameter) does not matter; how many there are does.
- **A body that returns `impl Trait` pays five to six times more.** `fn setup(self) -> impl Tick<Self>` is such a body. A proof made elsewhere is not reused in it; a second proof in the same body is. This looks like a fault of the new solver ([`design-plan.md`](design-plan.md), "TODO: the compiler"). Under the old solver the penalty is about two.
- **A bound is checked when the method is found, before its argument is read.** A bound whose own type is known then is worked through twice. One whose own type is the argument is put aside until the argument is known.
- **Each projection of an impl proves that impl's where-clauses again.** One trait that carries three associated types behind many checks is dearer than three traits.
- **A goal that names the module or the list of entries is not shared between modules.** A walk parameterised by them was twice as dear as one that is not.
- **The first entry of a pipeline is a fixed cost**: 2.1M to 2.5M in the proof of `Tick` and 0.8M in the build, mostly the walk of the list through its carriers. A second entry adds almost nothing there.
- **For scale**: `.map(f)` and `.filter(f)` on a standard iterator cost 0.6M each with a function and 2.5M to 2.9M with a closure. A step of a pipeline as a plain method with no check costs 0.5M to 1.0M.

## What was tried

"Descriptor" says whether the change read the descriptor of what it touched. The gains are those measured when each change landed, new solver.

| Change | Gain | Descriptor | Note |
| --- | --- | --- | --- |
| A step is one inherent method on the tip, with no step trait and no config (`CtxConfig`, `SetX`, `ApplyPatch`) | `.map` 10.5M to 4.3M | **no**: the config of a step was removed | the largest single gain |
| An entry is appended by one table by the state of the list | `.map` 4.3M to 2.4M | **no**: one impl per state | the owner accepted it then (rule 13) |
| The checks of a step are keyed on its argument (a mirror trait: `AppliedTo`, `OpensOn`, `InitInto`, `Replaces`) | `.apply` 17.8M to 5.1M with the next row; `.inject_resources` 7.6M to 6.1M; `.init_state` 12.9M to 11.3M; `.filter` 5.1M to 4.2M | neutral: the same checks, asked from the other side | changed one diagnostic for the better (a second `.init_state` prints its code) |
| "No state, no provide" is a requirement of `Operator`, not of every `.apply` | 0.35M per `.apply` | yes: a status of the bean's descriptors | |
| `.build()` closes the block without admitting an empty filter; the init slot is asked by the pipeline only | empty module 7.7M to 6.75M | neutral | |
| `.init_state` does not ask the view of the init function; the pipeline asks it, as for `.map` | module with state and init 18.3M to 11.3M | neutral: a check asked twice is asked once | codes 3, 4, 5 point at `setup`, not at the call |
| `.filter` loses three bounds that checked nothing | 0.2M | neutral | |
| `.apply` asks `Claim::Reach` once | 0.2M | neutral | |
| The write flag of a claim is a fact of its shape (`ClaimShape::Writes`) | 0.8M per module with a claim | **yes** | |
| A new query starts with no live claim (`Idle<()>`); `InjectDesc` has one impl per carrier | 0.7M to 1.2M per module | partly: the status stays on `InjectDesc`, but the fork is made in the impl head, not stated by the carrier | |
| `On<E, I>` and `()` are walked directly, with no `NodeForm` body | `.filter(Ev::ON)` 0.7M | **no** | reverted first |
| A claim of one bean is not walked over the slot marks (`Clash`) | 0.4M | **no** | reverted first |
| `Hand` and `Steps` by the state of the list | 0.85M per module with an entry | **no**: `CarrierDesc` was no longer read | reverted first |

What did not pay, or cost more:

| Tried | Result |
| --- | --- |
| Chains of `&` and `\|` as flat lists | slower with shared tables; equal with one impl per length, and the library 69% dearer |
| One walk of a filter that also names the module and the entries | twice as dear (8.0M against 4.2M) |
| One bundle of facts in place of several associated types; one trait behind a method in place of several bounds | 0.4M to 0.5M dearer |
| Every projection of an impl bound to a parameter | no change |
| A proof made first in a plain item | no change inside `setup` |
| `Hand` as one blanket over `CarrierDesc` | 0.2M dearer per module with an entry, and five probes lose `PipelineError<10>` unless the filter bean is checked at the step |
| A filter bean checked whole at `.filter`, with a joined status (`AskDesc`) | keeps the codes; 2.65M dearer per module with a filter bean |
| `setup` that hands the pipeline to a receiver, in place of `-> impl Tick<Self>` | halves a module; ruled out: it changes the user's signature, and with a concrete receiver the event becomes a run-time value |

## Where the code stands

At the state before the series (measured then, new solver): any builder step about 10.5M; `.apply` of a new operator 17.8M; an empty `setup` 7.7M; 300 modules with 16 `.apply` each 9.4 s.

At the end of the series, for comparison, per call: `.map` 2.4M, `.filter(Ev::ON)` 3.2M, `.inject_resources` 4.8M, `.init_state` 3.1M, `.apply` 6.6M; a module with two operators 15.0M over an empty one of 6.8M.

## The second attempt

Item 1 is implemented; the rest is not started. In the order of what paid most, each to be designed so that it reads its descriptor, and shown to the owner before it is written:

1. **The step and its config.** The first row gave more than all the others together, and it removed a descriptor. The question for the design: what a step needs from a config descriptor, and whether the config can stay while the chain behind it (the step trait, the patch, the seal) is shortened. The measured cause was the number of traits between the call and its next tip, not the config as such.

   Measured on `.map` in a copy of the crate (a second `.map` of a module, new solver; the whole test suite passes with the last form). Today a step goes through five traits: its step trait (`MapStep`), `ApplyPatch`, the config (`CtxConfig` for `SetMap`), its seal (`SealMap`), the push.

   | Form | `.map` |
   | --- | ---: |
   | today: step trait, patch, config, seal | 10.62M |
   | the method asks the config (`SetMap<H>: CtxConfig<C>`): no step trait, no `ApplyPatch` | 8.23M |
   | the same, and `CtxConfig` and the seal ask nothing of the context and of the result | 8.00M |
   | the same, and one projection (`Out`; no `ScopeOf` for a step that keeps the scope) | 7.40M |
   | the same, and the config is the seal: one impl of `CtxConfig` on the concrete `Ctx` | 6.12M |
   | the config describes the whole tip: `impl CtxConfig<Init<E, Ctx<…>>> for SetMap<H>`, `Out` is the next tip | 6.22M |
   | for comparison, no config at all (the reverted form) | 4.3M |

   So the proposal for the design: **a step is its config.** `CtxConfig` stays the one descriptor of every step and becomes the only trait between the call and the push: the method asks `SetX: CtxConfig<Self>` and returns its `Out`, which is the next tip, scope included. The step traits, `ApplyPatch`, the seals and `ScopeOf` go: each only carried the config's answer one trait further. The bound's own type holds the argument of the step, so it is put aside until the argument is read, with no mirror trait. It keeps 41% of what a step costs today, against 59% for the form with no config.
   **Implemented for all ten steps, approved by the owner.** Kept beside the configs: `ApplyStep` (named operators and `#[alias]` are written with it), `SealBuilt` and `SealDestroy` (a check by status and its message), `SealForward` (a list of children pushes through it). All 328 tests pass. Measured on the crate, new solver, per call:

   | Step | Before | Now |
   | --- | ---: | ---: |
   | `.map` | 10.99M | 6.72M |
   | `.filter(Ev::ON)` | 11.00M | 6.63M |
   | `.filter(A::MUT)` | 10.56M | 6.21M |
   | `.inject_resources` (first) | 13.00M | 9.07M |
   | `.init_state` | 18.63M | 13.25M |
   | `.apply` (first operator) | 19.14M | 14.19M |
   | `.apply` (second operator) | 16.82M | 11.99M |
   | `.build()` | 2.44M | 2.05M |

   Whole modules over their declaration: `.inject_resources` with a `.map` 35.28M to 26.54M; one `.apply` 31.62M to 26.03M; two operators 50.92M to 40.66M; an empty module 8.19M to 7.85M.

   **After the merge with main** the same form was ported onto main's step modules (`container/operators`). main has no `.on_destroy` step: a block of `Destroy` is opened by `.filter(Destroy::ON)` and its `.map` stores the destroy system, so `SetFilter` and `SetMap` each have a second impl for that policy, and `SealDestroy` is gone with the old step; `.try_init_state` has its own config, `SetTryInit`. `SealBuilt` and `SealForward` stay. The 311 tests of the merged tree pass. The numbers above were measured before the merge and not again after it.

2. **The checks keyed on the argument.** Done by item 1: the bound of a method is on its config, which holds the argument. No mirror trait is needed.
3. **A check asked twice** (`.init_state` and the pipeline; `Reach` in `.apply`). Neutral.
4. **Facts that belong on a descriptor and are derived by a walk today** (`ClaimShape::Writes`; whether a claim is live). These go the owner's way already.
5. **The append and the walks of a list.** They paid 1.9M and 0.85M as tables by state. A form through `CarrierDesc` that is as cheap is not known; the blanket is dearer than what is there now.
