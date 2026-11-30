# Error codes

Pipeline and operator failures are zero-sized types with a numeric code. Workflow markers (`Valid`, `NeedInit`, `NeedBuild`, `WarnUnusedArgs`) stay named and are not in this table.

## How a code is reported

A descriptor computes a status: `Valid` or a coded error type. The step that needs it requires the status to be `OpOk`, and the compiler prints the status type: ``Descriptor::Status = `PipelineError<8>` ``. The **Source** column names the descriptor item that holds the status.

A misplaced `.init_state` is refused as a method call (`E0599`): the status is in the note of that error, as the unmet bound ``PipelineError<1>: OpOk``, not in its first line.

A fact the compiler cannot write as a type is reported by a note on a trait: a trait a data does not implement, or two types that are not the same. Those rows say **note** and name the trait.

| Type | Code | Name | Meaning | Source |
| --- | ---: | --- | --- | --- |
| `FilterError` | 1 | bad event | A nested event does not list the outer event in `EventInfo::Parents`. | note: `Under`, `NestOk` |
| `FilterError` | 2 | need wait | A live `Mut` is still held; the next `.inject_resources` needs a wait filter. | `InjectDesc::Status` |
| `FilterError` | 3 | not used | Was the child check of the removed in-system direct emit. The code is not reused. | |
| `FilterError` | 4 | bad event bit | An event in `.filter`, `.emit`, `Run::emit` or `Run::defer` has no emit bit (`EventInfo::Slot = NoBit`), is outside the module's `EventReg::Reg`, or shares a path with an event of another registry. | `FilterDesc::Bits` for an event with no bit at `.filter`; note: `HostedBy`, `InReg` for the rest |
| `FilterError` | 5 | slot not owned | `EventInfo::Slot` names a bit the registry gives no owner (`SlotOf`). | note: `EventSlot` |
| `FilterError` | 6 | not declared | `Run::defer` named an event the pipeline's `.emit` does not declare. A `const` assert: reported by `cargo build`, not by `cargo check`. | `const` assert on `Update::DESC` |
| `FilterError` | 7 | no event buffer | A declared `.emit` or a `Run::defer` names a scope event whose state does not hold an `EventBuf`, or which the module holds under `Get`. Also a scope event the module does not hold. | `PropertyKind::Defer` (the state), `Keeps::RequiredStatus` (the access); note: `DeferInto` for an event the module does not hold |
| `PipelineError` | 1 | init already set | `init_state` ran twice. | `Phase::Init` |
| `PipelineError` | 2 | too many systems | More than `MAX_MAP_SYSTEMS` (16) entries under one filter. | `Room::Status` |
| `PipelineError` | 3 | no default | A provided data or its state has no `Default`, so the module cannot create its slot. | note: `Creates` |
| `PipelineError` | 4 | not in reach | A system claims a data the module cannot lend: `Mut` of a data provided under `Get`, `Mut` of a shared inject (plain or `Dyn`), a data the module has no `At` for, an `At` index that names the entry of another data, or the value of a computed state. | `Claim::Reach` for `Mut` of a data under `Get`; note: `Claim` for a data the module does not hold; note: `Lend`, `Take` for a shared inject |
| `PipelineError` | 5 | no marker | An entry of `Provides` is a bare data. A provide names its access: `Get<P>` or `Mut<P>`. | `Keeps::Status` through `ProvidesDesc` |
| `PipelineError` | 6 | no pipeline | A data with no pipeline is run: a `.forward` names it, or `Run` is asked of it. It does not implement `Setup`. | note: `Setup` |
| `PipelineError` | 7 | child not read-only | `.forward(P::T)` names a child that provides a data under `Mut`. A child under `Get` changes nothing of its own: provide its data under `Get`. | `Keeps::RequiredStatus` over `ProvidesDesc::ReadStatus` |
| `PipelineError` | 8 | wrong forward marker | The marker of a `.forward` is not the marker of the provide: `P::T` names a child provided under `Get`, `P::MUT` one provided under `Mut`. | `Keeps::Writes` of the two accesses |
| `PipelineError` | 9 | not the module state | The init function does not return the state of its module. A module with `State = NoState` takes no `.init_state`: nothing outside the library makes `NoState`. `.try_init_state` returns `Result<_, ErrorCode>` over that state, and a `Virtual<T>` state takes none (`StateValue::TryInit`). | note: `InitOf`, `TryInitOf` |
| `PipelineError` | 10 | not a filter leaf | A filter scans a data (`X::MUT`) whose state is not `Persist<P>` of a tracked property (`P::Track = Yes`). Or a filter names a data that cannot be asked: the module does not provide it, the module cannot run it, the property of its state is not a `Filter`, or it is named with `T` and is not read-only: it provides a data under `Mut` or injects one for writing. | `StateValue::Scan` for a scan; note: `Admits` (at `.filter`) and `Passes` (where the block runs) for the rest |
| `PipelineError` | 11 | not a property | A state holds a raw value (`Persist<u8>`). `Persist` and `Virtual` hold a property: a named type with `Property`. | note: `Property` |
| `PipelineError` | 12 | not in use | A block of `Destroy` is a block like any other: it has no place of its own in the order. | — |
| `PipelineError` | 13 | buffer not kept | A computed state (`Virtual<T>`) holds an event buffer. It is kept (`Persist<T>`). | `PropertyKind::VirtualStatus` |
| `PipelineError` | 14 | not an operator | A pipeline applies a data that keeps a state or provides a data. An operator has no slot in its host: its state is `NoState` and its provides are empty. | `StateValue::Slotless` for the state; `Shape<Unprovided>` over `Provides` for a provide |
| `PipelineError` | 15 | operator not declared | A pipeline applies an operator (`.apply(O)`, or the operator's named step) that its data does not declare. List it in the `operators` of the data: one `Applies<O>` each. | note: `Applies` |
| `PipelineError` | 16 | destroy system out of place | `.release_state` before `.init_state`, or a second `.release_state`. Reported as a method call (`E0599`), like a second `.init_state`. | `Phase::Release`, `TakesEnd::Status` |
| `ClaimError<T>` | 1 | duplicate | Data `T` named twice with the same access in one claim list. | `Marks::Status` |
| `ClaimError<T>` | 2 | conflict | Data `T` named shared and exclusive in one claim list. | `Marks::Status` |

Use the type with the code, for example `FilterError<1>` or `ClaimError<Id, 1>`. Codes are unique **within** each type family, not across families.

In a claim list, what the module cannot lend (`PipelineError<4>`) is reported ahead of a clash (`ClaimError`).

## Failures with no code

- A fifth data in `impl_data!` is refused by the macro: "a module holds at most four data". Four is the limit today, not a rule of the design.
- Two `SlotOf` impls for one slot of one registry are a coherence error of the compiler (`E0119`).
- An `EventInfo::Slot` the registry gives to another event is a type mismatch on `SlotOf::Owner` (`E0271`).
- A pipeline built for one data and returned as the tick of another is a type mismatch on the data of the context (`E0271`).
- A `.forward` of a child that has no `Default`, or that injects a data the module does not hold, is reported on `ChildDesc`: the module cannot run the data as a child.

## What a module holds

`At<P>` names the slot of data `P` in the module's `Entries`. `impl_data!` writes it from the order of the lists, or it is written by hand. The compiler cannot search a tuple for a type, so "the module does not hold this data" is a missing `At` impl: a note, not a status. The entry at that index must name `P`: an index that points at the entry of another data is `PipelineError<4>`.
