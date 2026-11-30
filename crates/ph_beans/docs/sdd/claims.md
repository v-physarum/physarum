# Linear claims

> **Status: built, measured, and taken back.** The flat form of this document was landed (`2d14fe9`) and reverted. The owner decided that a filter goes back to the recursive AST of pairs (`And<A, B>`, `Or<A, B>`), and `&` has one output type, so the claim reads pairs again as well. The crate is the code of `78b3bf4`. What was measured is under "Measured inside the crate" and "The claim alone"; the owner decided that the claim keeps the pairs while a module holds four beans (the question at the end).

Status: **proposal, not implemented.** A short design for the owner to correct before any code. [`design.md`](design.md) is not changed by it.

## The rule

A claim is a flat list. No type of a claim is built by nesting a claim in a claim: structural recursion is forbidden, and a tree is not formed and then flattened, it is never formed.

Today a claim is a binary tree. `*A::T & *B::MUT & *C::MUT` is `And<And<Get<..>, Mut<..>>, Mut<..>>`, a system takes `((a, b), c)`, and seven walks recurse over pairs: `ClaimShape`, `Claim`, `Marks`, `TakeView`, `Whole`, `Join`, `FromParent`. A module's inject list is the same tree.

## What it costs today

Measured outside the repository, on the pinned toolchain (1.100.0), type check only, 200 lists per crate, net of an empty crate. The probe repeats the crate's shapes: a tree of `And` read as pairs through a forward, against one flat tuple with one impl per length and groups of four past eight.

| Length | New solver: tree | flat | ratio | Old solver: tree | flat | ratio |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | 65 ms | 46 ms | 1.4 | 62 ms | 47 ms | 1.3 |
| 4 | 124 ms | 74 ms | 1.7 | 149 ms | 77 ms | 1.9 |
| 8 | 301 ms | 135 ms | 2.2 | 488 ms | 149 ms | 3.3 |
| 16 | 654 ms | 318 ms | 2.1 | 1957 ms | 378 ms | 5.2 |

By instruction count, which does not jitter, the ratio at 8 and 16 is 2.0 under the new solver and 3.1 to 4.0 under the old one. The probe is synthetic; a claim is one part of a pipeline's type, so the gain in the crate is smaller.

## The form

A claim is one of:

- `()`: nothing;
- a leaf: `X::T`, `X::MUT`, `*X::T`, `*X::MUT`, a `Dyn` entry;
- `All<I>`: a carrier whose only payload is a flat tuple `I` of two to eight leaves (rule 12).

`&` builds it and appends to it:

```rust
*A::T & *B::MUT            // All<(Get<State<A>>, Mut<State<B>>)>
*A::T & *B::MUT & *C::MUT  // All<(Get<State<A>>, Mut<State<B>>, Mut<State<C>>)>
```

The right side of `&` is a leaf. `A & (B & C)` does not compile, because a list is not a leaf: a list cannot be put in a list. More than eight leaves is out of reach today (a module holds four beans); when it is in reach, the carrier groups, as the list of systems does.

## What a user sees

A system takes a flat view, and the caller of a module lends flat:

```rust
fn pass_on(args: (&Num, &mut Num, &mut Num)) { … }   // was ((&Num, &mut Num), &mut Num)

Three::init((&first, &mut second, &mut third));
```

One leaf is still taken bare, and two leaves are still `(a, b)`. Only claims of three or more change. A module's inject list is a flat tuple, and its lend type is flat with no descriptor of its own: `InjectList` from the earlier attempt is not needed.

## The walks

No walk recurses over the list. The first plan, kept in the table below, wrote each fact as one blanket impl over the carrier with a strategy for a shared walk. It was built and measured inside the crate, and it is not what the crate has: every walk has **one impl per length** that names the leaves directly (see "Measured inside the crate").

| Fact | Today | Linear |
| --- | --- | --- |
| What a claim lends (`ClaimShape::Lent`) | pair impl | map: `Shape<LentOf<'a>>` |
| What a system sees and takes, the indexes (`Claim::Seen`, `Arg`, `Indexes`) | pair impl | map: one `Shape` strategy each |
| Whether the module can lend it (`Claim::Reach`) | pair impl, `JoinStatus` | the status `Shape` already joins |
| The whole slots a child is lent (`Whole`) | pair impl | map |
| Handing the borrows to a system (`Claim::arg`) | pair impl | map over values: `Each` |
| A bean claimed twice (`Marks`) | pair impl, threads the marks | fold |
| Taking the borrows out of the module's tuple (`TakeView`) | pair impl, threads the rest | fold |
| Appending the injects to the borrows (`Join`) | pair impl, threads the tuple | fold |

The map walks exist: `core::shape::Shape` for types and `core::each::Each` for values, one impl per length to eight. A fold does not: `Marks`, `TakeView` and `Join` carry a state from one leaf to the next, which a slot-wise map cannot. They need **one new shared walk**, a fold over a flat tuple, with one impl per length, written once and used by the three.

## Filters: an AST whose chains are flat

A filter keeps its AST: a condition needs `&`, `|`, `!` and `Ev::ON[…]`, and nodes of different kinds stand inside each other. What changes is a chain of one operator. Five conditions joined by `&` are **one node with a flat list of five**, not four nodes nested in each other:

```rust
A & B & C & D & E          // All<(A, B, C, D, E)>
A | B | C                  // Any<(A, B, C)>
(A | B) & C & !D           // All<(Any<(A, B)>, C, Not<D>)>
```

- `&` builds `All<I>` and appends to it; `|` builds `Any<I>` and appends to it. Both carriers hold a flat tuple of two to eight elements.
- A node is never a direct element of a node of its own kind: `A & (B & C)` and `A | (B | C)` do not compile. Written without the brackets they are the flat list.
- An element of a filter list is any other node: a leaf, `Not<…>`, `On<…>`, or the list of the other kind.
- An element of a **claim** list is a leaf only. `Any`, `Not` and `On` are not claims, as today.

`&` is one operator for claims and filters, so `.inject_resources(A::T & B::MUT)` and `.filter(Valid::T & Alive::T)` have one type, `All<I>`, and each side reads it with its own walks. The filter walks that read `PairBody<A, B, JoinBoth>` and `PairBody<A, B, JoinEither>` today read the flat list of `All` and of `Any` instead.

The depth of a filter's type is then the depth of the condition as it is written, not the number of its terms.

### What the flat chain costs in the filter walks

Found while starting the work, by reading the walks. A claim walk computes types only. A filter walk also computes **constants** over its children, and reads them at run time in order:

- `Collect`: `MASK` and `NEED` (masks joined with `or`), `SCANS` (a sum), and the const match `Against<M>::MATCHES` (`&&` for `&`, `||` for `|`);
- `Passes`: `ASKS` (`||`), and `passes(…)`, which gives each child its scan cursor at the sum of the scans before it;
- the drain of deferred events, and the admission of filter beans to the init part.

Over a pair each of these is one impl. Over a flat tuple a constant cannot be folded by a shared walk: stable Rust has no const trait functions, so a generic table cannot call the join of a strategy. That is the reason `Steps` has a table of its own today.

Two ways to write them:

- **One impl per length in each walk.** About six walks with constants, lengths two to eight: some forty impls. This is the family of impls per length that the rules reject.
- **Shared constant tables by kind of value.** One table for a `bool` (all, any), one for an `EmitMask` (or), one for a count (sum, and the sum before each slot, for the cursors), each with one impl per length, each taking a strategy that names the constant of a slot. About three tables once; every filter walk is then a strategy and one blanket impl.

The second fits the crate (`Shape`, `Each` and `Steps` are tables of that kind), and the owner chose it.

Its shape, compiled as a probe: **one** table serves every kind of value. The strategy trait has defaulted constants, and a walk sets the one it reads:

```rust
/// What a strategy says of one slot.
pub trait SlotConsts<E> {
    const MASK: EmitMask = EmitMask::EMPTY;
    const COUNT: usize = 0;
    const FLAG: bool = false;
}

/// The constants of a flat tuple under strategy `F`: one impl per length.
pub trait Consts<F> {
    const OR: EmitMask;
    const SUM: usize;
    const ALL: bool;
    const ANY: bool;
}
```

A second table runs the slots in order at run time, each with the count of the slots before it, for the scan cursors. The probe gives the same constants and the same cursor offsets as the pairs do.

Measured as above (1.100.0, 200 chains per crate, five constants and one run-time walk per chain), by instruction count, which does not jitter; the wall times of this run were too noisy to quote:

| Length | New solver: pairs | tables | ratio | Old solver: pairs | tables | ratio |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | 717 M | 915 M | 0.78 | 739 M | 942 M | 0.78 |
| 4 | 1298 M | 1433 M | 0.91 | 1384 M | 1489 M | 0.93 |
| 8 | 2518 M | 2461 M | 1.02 | 2747 M | 2561 M | 1.07 |
| 16 | 5099 M | 5709 M | 0.89 | 5799 M | 6038 M | 0.96 |

That first form gave every constant a strategy of its own, five per walk, and at two elements it cost a quarter more than the pairs. The form to build has **one strategy per walk**, which names every constant of a slot at once; the table then has one constant per fold a walk needs. Measured the same way, ten runs:

| Length | New solver: pairs | one strategy | ratio | Old solver: pairs | one strategy | ratio |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | 706 M | 739 M | 0.96 | 731 M | 771 M | 0.95 |
| 3 | 998 M | 931 M | 1.07 | 1051 M | 979 M | 1.07 |
| 4 | 1297 M | 1122 M | 1.16 | 1379 M | 1178 M | 1.17 |
| 8 | 2518 M | 1885 M | 1.34 | 2747 M | 1997 M | 1.38 |

At two elements the constants cost 4% more than over a pair (one millisecond over 200 chains); from three on they cost less. With the type walks, which are 1.3 times cheaper at two, a flat chain is not dearer than the pairs at any length.

The code is the same. The run-time walk of a chain, compiled in release for lengths 2, 4 and 8, is identical instruction for instruction to the one over pairs: the cursor offsets fold to constants in both.

The claim half of this design does not depend on this choice.

## Measured inside the crate

Both forms were built on the crate, each with every test green, and compared with the pairs: the code before this rework (`5c1606e^`; the widened `AddItem` on top of it changes no number by more than 1%). `rustc` alone on the command cargo runs, no incremental cache, toolchain 1.100.0, median of 15 runs, instructions retired. The test files are the two largest; `schedule.rs` is the same source for the three, `tree.rs` differs only in the flat views.

| Compiled | New solver: tables | per length | Old solver: tables | per length |
| --- | ---: | ---: | ---: | ---: |
| `schedule.rs` (a user of the crate) | +1.3% | +0.7% | +12.3% | 0.0% |
| `tree.rs` (a user of the crate) | +1.5% | +1.0% | +25.5% | −1.3% |
| the library itself | +24.1% | +69.3% | +22.8% | +51.2% |

The percentages are against the pairs. Wall time agrees in sign and is noisier.

- **Strategies over shared tables** cost a user of the crate more than the pairs, a quarter more under the old solver. A fact of a claim is then a pass of a shared table (three of `Shape`, one of `Each`, a fold) where a pair had one impl with five associated types.
- **One impl per length** costs a user what the pairs cost: the chains in the tests are two or three long, and at that length the two are equal. The gain of the flat list is at longer chains (the first table of this document), which the tests do not have.
- The library itself is dearer to check with either form, once per clean build: about 90 ms more with the impls per length. The cost is the impls of the long lengths: written to four instead of eight, the same form costs 17% more than the pairs, not 69%. `&` and `|` share one impl per length (the join kind is a strategy, `Joins`), which halves the impls of three walks.

The earlier probes compared the pairs with one impl per length, so their gain did not carry over to the tables. The owner then chose the impls per length.

### The claim alone

A probe with no filter: 40 modules, each with one claim of `n` beans and two systems, compiled against the pairs and against the flat form. Instructions of `rustc`, median of 11. A module holds four beans at most, so four is the longest claim there is.

| Claim of | New solver: pairs | flat | change | Old solver: pairs | flat | change |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 (control) | 2.253 | 2.256 | +0.1% | 2.877 | 2.879 | +0.1% |
| 2 | 2.582 | 2.647 | +2.5% | 4.713 | 4.627 | −1.8% |
| 3 | 2.913 | 3.022 | +3.7% | 6.802 | 6.394 | −6.0% |
| 4 | 3.251 | 3.369 | +3.6% | 9.073 | 8.102 | −10.7% |

Billions of instructions. Under the new solver, which is the one the crate is judged by, a flat claim costs more than the pairs at every length a module can have: about a tenth more of what the claim itself adds (at four, 1.11 against 1.00 over the control). Under the old solver it costs less, and the gain grows with the length.

The cost of checking the library, by the same measure (new solver, billions of instructions): 1.96 with the pairs, 3.33 with the flat form. Of the 1.37 added, the impls per length of the claim walks are 0.79 and those of the filter walks 0.62.

So neither half pays under the new solver at the lengths the crate has: the filter is level for a user and dearer in the library, the claim is dearer in both.

## What is removed

- `And<A, B>` and `Or<A, B>`, replaced by `All<I>` and `Any<I>`; the forward `impl ClaimDesc for And<A, C>`; the bodies `PairBody<A, B, K>` of the filter walks.
- The seven pair impls listed above. `FromParent` keeps its slots for now; it is not on the path of a pipeline.
- The nested view of a system (`((a, b), c)`) from the tests that have one: two files.

## Order of work

Each step is one change on `ph_beans`, with `cargo fmt`, clippy, the tests and `perf.rs` green, and its type-check cost measured through `ph_bench_build` under both solvers.

0. `AddItem` widened to eight. Done as preparation. One thing a user sees changes with it: a module with injects holds four beans, where the append to its borrows stopped at three.
1. The carriers `All<I>` and `Any<I>`, `&` and `|` that append to them; the filter walks and the claim walks (`ClaimShape`, `Claim`, `Whole`, `Marks`, `TakeView`, `Forwards`) read the flat lists, one impl per length. Done in one change: `&` has one output type.
2. `Join` over a flat list.
3. (merged into step 1)
4. Flat inject lists in `impl_bean!`, three injects, and the pair impls deleted.
5. The cap of four beans (`Take`). Raising it toward eight is its own change.

## Verified

Compiled as a standalone probe on 1.100.0, outside the repository:

- `&` builds `All<(…)>` and appends; `A & (B & C)` is refused (`All<…>: Leaf` is not satisfied).
- One blanket `impl Claim for All<I>` over the shared map walk, with the lifetime of the view in the strategy (`LentOf<'a>`), beside the blanket that forwards a wrapper such as `Live<C>`: the two do not overlap, because the carrier is a local struct. A blanket over bare tuples would overlap.
- A system written `fn(args: (&A, &mut B, &mut Z))` is accepted for a claim of three.

Reasoning only: every row of the walks table beyond `Lent`; the fold; `Any<I>` and the filter walks over the two flat lists; the cost inside the crate.

## Decided by the owner

- A filter keeps its AST, and a chain of one operator is a flat list: five `&` are one list of five. `&` and `|` become flat together with the claim. **Withdrawn** after the measurement inside the crate: a filter is the recursive AST of pairs again.
- The append table is `AddItem`, widened to append to a tuple of up to seven, with the group steps of the list of systems bounded to the short lengths. The text of rule 13 changes with it, in the edit of `design.md`.
- One new shared walk, a fold over a flat tuple, with one impl per length.
- `And<A, B>` and `Or<A, B>` are replaced by `All<I>` and `Any<I>` and deleted.
- The view of a system for three or more claims is flat: `(a, b, c)`.
- `BeanInfo::Injects` is a plain flat tuple; the trait is not changed.
- The constants of the filter walks are read through shared constant tables, not through one impl per length in each walk. **Withdrawn** after the measurement inside the crate: every walk over a flat list, of a filter or of a claim, has one impl per length. The shared fold of the line above is not built for the same reason.

## Open questions

0. **A linear claim after the revert.** `&` builds pairs again, so a claim is a tree of pairs, read by recursion. A linear claim would now need a form of its own that does not go through `&` (a flat tuple handed to `.inject_resources`, for one), and by the measurement above it would cost more under the new solver up to four beans. *Recommendation: keep the pairs for the claim while a module holds four beans; measure again when the cap rises toward eight or sixteen, where the first table of this document shows the flat list ahead.* **Decided by the owner: the claim keeps the pairs.** It is measured again when the cap of beans rises.

1. **The order, given that `&` is one operator.** The claim walks cannot move to `All<I>` while a filter still reads `And<A, B>`: `&` has one output type. So either the constant tables land first and everything moves in one change, or `&` moves in one change with the filter walks written per length for now and collapsed onto the tables after. *Recommendation: tables first, then one change.* Closed: everything moved in one change, with the walks written per length.
2. **The length the impls are written to.** Eight today, which is what makes the library dearer to check. Written to four, most of that cost is gone, and a chain of five to eight would need a group. *Recommendation: keep eight until a measurement of a user build says otherwise; the cost is paid once per clean build.*
