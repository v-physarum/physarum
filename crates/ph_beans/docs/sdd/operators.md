# Operators

Status: **accepted by the owner and implemented**: steps 0 to 5 of the order below are done. [`design.md`](design.md) describes the operator since its own edit (step 5); this document keeps the reasoning, the cases and the decisions.

The idea it works out, in the owner's words: there are base operators such as filters and systems, and everything else is derived from them. A derived operator is a bean declared with a derive, it names the beans it uses, and a module calls it in `setup` like a built-in step.

What was compiled and what is reasoning only is listed in [Verified](#verified).

**After the merge with the main line.** The code lives in `container/operators/apply/`. This document was written before the merge and keeps the names of that time; where they differ, the main line holds:

- The derive is `#[derive(Module)]`, not `#[derive(Bean)]`; `#[config(type = operator)]`, `#[operators(…)]` and `#[alias]` are as written here.
- There is no `.on_destroy`: destroying is the event `Destroy`. An operator applied in a block of `Destroy` runs the blocks of `Destroy` of its own pipeline.
- A bean has one scan cursor, kept beside its state. A scan inside an operator takes the change, and a scan of the same bean in the host after it does not see it. The text below that gives each scan its own cursor no longer holds.

## Words

`design.md` uses "operator" for the builder value (`{Operator}<E, C>`, for example `Init<E, C>`). This text needs four separate words.

| Word | Meaning | Today |
| --- | --- | --- |
| **tip** | The pipeline under construction. | `Init<E, C>` |
| **step** | A builder method: an inherent method, a named step trait with `Out`, one config (rules 5 and 9). | `.filter`, `.map`, … |
| **entry** | What a step leaves in the open block, for a walk to run. | `MapEntry<H>`, `Forward<P, B>` |
| **operator** | A bean with a pipeline of its own, which a module runs as one entry of the module's pipeline. | new |

## Model

An operator is a bean. `BeanInfo` already describes it, with no new associated item:

| `BeanInfo` | An operator |
| --- | --- |
| `Provides` | `()`: it owns no bean. |
| `Injects` | Its use list: the beans of the host module it reads and writes. |
| `State` | `NoState`: it keeps nothing. |

It has a pipeline: `Operator` makes it a `Setup`.

Its pipeline is written in one plain impl on the struct, `impl Operator for Fade`, with the base steps, and sealed with `.build()`. A host bean first **declares** the operators it uses, `#[operators(Fade)]`. Then it applies one in either of two ways: by the name its author gave it, `.fade()`, or with the step, `.apply(Fade)`. An operator that is not declared on the bean cannot be applied in its pipeline. That step stores one entry in the host's open block. When a walk reaches the entry, the operator's pipeline runs for the same event, over the slots of the host that its use list names.

This is the mechanism of `.forward`, without the provide slot. A child module is run from the `Node` its parent keeps for it, because it has a state and provides of its own. An operator has neither, so the host keeps nothing for it and does not list it in `#[provide(…)]`. The same walk runs both (`Child`, `WalkStrategy::enter`, `Drive::pass`), and the same check reads the use list (`Injects: Claim<B>`).

Three properties follow from the operator having its own sealed pipeline, and they are the reason this model is proposed over splicing an operator's steps into the host (see [Rejected: an inline fragment](#rejected-an-inline-fragment)):

1. **Its type is named.** The host's tip grows by one entry, `Applied<Fade, App>`. The operator's systems stay behind `impl Tick<Fade>`, so no function item has to be named in a signature.
2. **Its effect on the host is a fact of its descriptor, not a leak of its steps.** The operator's blocks run under the host's current filter and under their own; its filters do not become the host's. What the host's context becomes after the step is computed from the operator's descriptor, its use list (see [What an operator does to the context](#what-an-operator-does-to-the-context)).
3. **It costs the host one entry.** One of the sixteen entries of a block, however many systems the operator has. The operator's pipeline is type-checked once, where it is declared.

An operator can be used by any module that holds the beans it uses, and tested alone: `Fade::init(injects)`, `Fade::emit(event, &mut instance, injects)`, like any module.

## Base set and what is derived

The owner names two base operators, filters and systems. Read against the code, the base set is three concepts. The eight steps of today sort under them, and none of the five steps the task asks about can be written as an operator over `.filter` and `.map` alone.

| Concept | What it is | Steps |
| --- | --- | --- |
| **Filter** | Opens a block: one test for every entry under it. Sets the event scope; a scan is also a wait. | `.filter` |
| **System** | A pure function over the view of a claim. `Sys<B, A, H>` is one storage type for every place a system stands. | `.map` (an entry of the open block), `.init_state` (the init slot), `.on_destroy` (the end slot), and `.inject_resources`, which names the claim of the systems after it |
| **Pipeline as an entry** | A sealed pipeline of another bean, run by a walk of this one. | `.forward` (the bean has a slot), `.apply` (new: it has none) |

`.build()` seals the tip and `.emit` is a declaration; they are neither base operators nor derived ones.

Every **user-defined operator is derived**: a bean whose pipeline is written with `.filter`, `.inject_resources` and `.map`, applied through the third concept.

For each existing step, whether it can be a derived operator, and what it would need from the base set if it cannot:

| Step | Derived over filter + system? | Why, and what it would need |
| --- | --- | --- |
| `.inject_resources` | No. It is part of the system concept. | A system reads the claim that is live at its `.map`; nothing else sets it. It could disappear only if a system named its own claim (`.map` of a type with a use list). That changes `.map`, the wait model (`InjectDesc`, `FilterError<2>`) and every pipeline written so far, for no new ability. Keep it. |
| `.init_state` | No. It is a system in another place. | It runs once in `Run::init`, returns the state of the module, and moves the phase (`NeedInit` → `NeedBuild`). A `.map` system returns nothing and runs on an emit. An operator keeps no state, so it never calls it. |
| `.on_destroy` | No. Same as `.init_state`. | It runs in `Run::destroy` over `&mut` the state. Only a bean with a resource state has one. |
| `.forward` | No. It is the third concept itself. | A system sees the view of its claim and nothing else. Running a child needs the walk (the emitted event or the deferred path), the scan cursors, the child's node, and a place in the init part (`Enlist`). Giving those to a system would end rule 18 (a system is pure and never emits). `.forward` and `.apply` are two forms of one base step: `.forward(P::MUT)` is "apply the operator `P` that has a slot". |
| `.emit` | No. It is a declaration. | It stores no entry and runs nothing: it unions a path into the emit tree, and `Update::DESC` reads it for `Run::defer`. Filters and systems do not touch the emit tree. For an operator to declare a deferred event, the descriptor of its entry (`Steps`) would have to join the operator's declared emits into the host's `ModuleDesc`; today a child's `.emit` is not seen by its root. |

So the smallest honest base set is **filter, system, pipeline-as-an-entry**. The model does not reduce the number of built-in steps. What it adds is that a user can make new steps without touching the library, and that `.forward` gets a second form that needs no slot.

## Typing of a user operator

### What the user writes

An operator is an ordinary struct. Its impl has one item, and no generic parameter or associated type:

```rust
impl Operator for Fade {
    fn setup(self) -> impl Tick<Self> {
        Self::query().inject_resources(*Visual::MUT & *Out::MUT).map(fade).build()
    }
}
```

A generic parameter is allowed where the struct has one (`impl<const K: u8> Operator for Kit<K>`), and never required.

The author also **writes a trait that names the operator**, and a bean calls that name in its `setup`: `Self::query().fade().build()`. See [Applying an operator](#applying-an-operator).

### What the library adds

```rust
/// An operator: a struct with a pipeline of its own.
pub trait Operator: BeanInfo + Sized
where
    Self::Injects: ClaimShape,
{
    /// The pipeline of the operator, written with the base steps.
    fn setup(self) -> impl Tick<Self>;
}

// An operator is run as any bean with a pipeline is.
// Generics: `O` operator.
impl<O> Setup for O
where
    O: Operator,
    O::Injects: ClaimShape,
{
    fn setup(self) -> impl Tick<Self> {
        Operator::setup(self)
    }
}

/// Next pipeline after `.apply`.
/// Generics: `O` operator.
pub trait ApplyStep<O> {
    /// Pipeline with the operator stored under the current filter.
    type Out;
    /// Stores the operator.
    fn apply(self, operator: O) -> Self::Out;
}

// Generics: `E` event, `C` context.
impl<E, C> Init<E, C> {
    pub fn apply<O>(self, operator: O) -> <Self as ApplyStep<O>>::Out
    where
        Self: ApplyStep<O>,
    {
        ApplyStep::apply(self, operator)
    }
}
```

The generic code is the library's, written once. The one blanket impl makes every operator a bean with a pipeline (`Setup`), so the existing walk, `Info`, and `Run` (an operator tested alone) need nothing new. A module still writes `impl Setup for App` beside it; the two do not overlap.

`.apply` follows rules 5 and 9 like every step: the inherent method returns `<Self as ApplyStep<O>>::Out`, the step is `ApplyPatch<SetApply<O, E>>`, the config is `impl<C, O, E> CtxConfig<C> for SetApply<O, E>`, and a seal on `Ctx` pushes the entry. Nothing in the signature spells a `Ctx`.

### Applying an operator

A bean applies an operator in its `setup` in either of two ways. Both do the same thing and report the same errors, on the call.

```rust
Self::query().apply(Fade).build() // the step
Self::query().fade().build() // the named trait
```

**The named trait is written by the author**, in the simplest form there is: each method takes `self` and its arguments, and returns the operator it stands for.

```rust
#[alias]
pub trait DoFade {
    fn fade(self) -> Fade {
        Fade
    }
}
```

The derive of the operator does not write it: a method may need arguments, and only its author knows them.

```rust
#[alias]
pub trait DoPaintOn {
    fn paint_on<F: 'static>(self, _filter: F) -> PaintOn<F> {
        PaintOn::default()
    }
}
```

An argument reaches the operator through its type: an operator is run from its type alone (`Default`), as a child is, so a value an argument carries is not kept. `Self::query().paint_on(Frame::ON)` applies `PaintOn<On<Frame, ()>>`. A trait may hold several methods.

`#[alias]` is an attribute of `ph_derive`. It turns the trait above into the trait a pipeline can call:

```rust
pub trait DoFade: Sized {
    fn fade(self) -> <Self as ApplyStep<Fade>>::Out
    where
        Self: ApplyStep<Fade>,
    {
        let operator: Fade = { Fade };
        ApplyStep::apply(self, operator)
    }
}

// Generics: `E` event, `C` context.
impl<E, C> DoFade for Init<E, C> {}
```

For each method it keeps the name, the generic parameters and the arguments; the return type becomes the next pipeline; the bound and the impl are added. The author writes no `where` and no generic impl. A trait of the generated shape can also be written by hand, without the attribute.

The bound is on the method, and that is what puts the error **on the call, with its exact code**. The compiler treats a method whose own bound fails as a call that cannot be made (`E0277`) and prints the failed check. A bound on the trait or on its impl would make the method "not found" (`E0599`) with one message for every cause.

**An operator that is not in `#[operators(…)]` of the bean is not applied**, and the error says so:

```text
error[E0277]: `Fade` is not among the operators of `Silent`: Descriptor::Status = `PipelineError<15>`
   |
   |         Self::query().fade().build()
   |                       ^^^^ `Fade` is not among the operators of `Silent`
   |
   = note: list it in `#[operators(…)]` of `Silent`; PipelineError<15> — docs/errors.md
```

### How the use list becomes a claim

Two levels, the same two as for a claim list (`design.md`, "Two validation levels"):

1. **Inside the operator.** Its `Beans` are its `Injects`. Its systems claim them with `.inject_resources`, checked by `Claim<Fade>` and `OpDesc<Fade>` in the operator's own `setup`. A system that claims a bean outside the use list fails there, with `PipelineError<4>`.
2. **At the host.** `.apply` requires `<Fade as BeanInfo>::Injects: Claim<B>` for host `B`. `Claim::Indexes` names the slots of `B`; the walk leases those slots, whole, from the borrows of one call (`Whole`, `Lease`) and passes them to the operator's pipeline as its injects. This is the path a child's injects take today.

### Which beans an operator fits

An operator is not written for one module. It fits **any bean with a pipeline that holds every bean of the use list**, as a provide or as an inject, in any order and beside any other beans. The bean says so by declaring the operator, and the fit is checked at that declaration. The modifiers are checked per bean, by the rule a claim already follows (`Keeps::Lends`, read through `Claim::Reach`):

| The host holds the bean under | The operator uses it as `T` | The operator uses it as `MUT` |
| --- | --- | --- |
| `MUT` | fits | fits |
| `T` | fits | **does not fit**: `PipelineError<4>` |
| not held | does not fit: `PipelineError<4>` | does not fit: `PipelineError<4>` |

A host that holds more access than the operator asks is lent down: `&mut` is read as `&`. A host never lends more than it holds. The check is `Injects: Claim<B, Reach: OpOk>`. It stands on the declaration, so a bean that lists an operator it cannot lend to is refused at `#[operators(…)]`, whether or not its pipeline applies the operator.

### The declaration on the host

```rust
/// Bean `Self` declares operator `O`: `#[operators(O)]`.
/// Generics: `O` operator.
pub trait Applies<O: BeanInfo>: BeanInfo
where
    O::Injects: Claim<Self, Reach: OpOk>,
{
}
```

`#[operators(A, B, C)]` becomes one `impl Applies<O> for Host {}` per operator, as `#[provide(…)]` becomes one `At<P>` per bean. The impl is the declaration. Its `where` clause is the fit check, so the compiler proves it where the impl is written.

`.apply` asks the declaration from the side of the operator, `O: DeclaredBy<B>`, a hidden trait with one blanket impl over `B: Applies<O>`. With the bound written `B: Applies<O>` the compiler infers the operator from the impls of the bean before it reads the argument: a bean with one declared operator that applies another got "expected `Show`, found `Fade`", and a bean with none got `E0599`. Asked from the operator's side, both are `PipelineError<15>` on the call.

A list in `BeanInfo` (`type Operators`) would not replace the impls: the compiler cannot search a tuple for a type, which is why `At` exists. `BeanInfo` stays as it is.

### What an operator does to the context

An operator changes the context of the host, so it decides the errors of the steps after it and whether the next operator may stand there. `.apply` is a config like any other step (`CtxConfig`), and its `Out` is computed from the operator's descriptor:

| Part of `Ctx<B, A, S, T>` | After `.apply(O)` |
| --- | --- |
| `T`, the tick | One more entry in the open block. |
| `A`, the live claim | `Live<O::Injects>`: the use list of the operator **replaces** the live claim, as `.inject_resources(use list)` would. |
| `E`, the event scope, and the open block | Unchanged: after the operator the host is back under the filter it had before it. |
| `S`, the status | Unchanged. |

The replacement is checked by the descriptor `.inject_resources` already reads, `InjectDesc<A, O::Injects>: OpDesc<B, Status: OpOk>`, on the step:

- An operator that **writes** leaves a live `Mut`. The next operator or `.inject_resources` is `FilterError<2>`, on its own call, until a filter waits on the write (`.filter(Visual::MUT)`).
- An operator that only **reads** leaves a live `Get`. Another operator or claim may follow it at once.
- A use list that names one bean twice is `ClaimError<T, 1>` or `ClaimError<T, 2>`, on the call.

So `.paint().show()` is refused on `.show()` when `Paint` writes what was live, and `.peek().peek()` of a reader is accepted. A `.map` placed straight after an operator takes the view of the operator's use list, since that list is the live claim.

**The filter.** An operator may open any filter inside itself. None of them reaches its host: after the operator, the host is under the filter it was under before the operator, in the same block, with the same event scope. The operator declares nothing for this and the host writes nothing. A system the host places after `.fade()` runs exactly when a system placed before it does.

This is what a sealed operator gives by construction: its filters are blocks of its own pipeline, and its host holds one entry.

**The status.** It does not pass. The operator has a `.build()` of its own: its status is sealed inside its `impl Tick<Self>`, and what the host can know is only that it is `PipelineOk`, because `Setup::setup` does not compile otherwise. The host's own status (`NeedInit`, `NeedBuild`) is about the host's state and is not the operator's to move.

`.forward` does not change the live claim today. Whether it should follow `.apply` is decided in its own change.

### Where the errors are reported

| Mistake | Reported at | Error |
| --- | --- | --- |
| The host applies an operator it does not declare | the `.fade()` / `.apply(Fade)` call in the host's `setup` | "`Fade` is not among the operators of `Silent`: Descriptor::Status = `PipelineError<15>`", note: list it in `#[operators(…)]` |
| The host declares an operator and does not hold a bean it uses | the host's `#[operators(…)]` | ``Descriptor::Status = `PipelineError<4>` (claim `(Mut<Visual>, Mut<Out>)`)``, note names the host |
| The host holds a bean under `T` and the operator uses it as `MUT` | the host's `#[operators(…)]` | ``Descriptor::Status = `PipelineError<4>` ``. The prototype's message does not name the bean; to be fixed in the implementation |
| An operator is applied after a live `Mut` (an operator that writes, or a claim) with no wait | the call of that operator | ``Descriptor::Status = `FilterError<2>` `` |
| A struct with a state or a provide is made an operator | its `impl Operator`, if `Operator` requires `Provides = ()` and `State = NoState` of the struct | proposed: `PipelineError<14>`, "not an operator". The prototype checks it on the step and reports `E0271`, which is not a status |
| The operator has no `Default` | the host's `#[operators(…)]`, if `Applies` requires it | a note on a trait, as for `.forward` today |
| A seventeenth entry in the block | the call | `PipelineError<2>` (`Room::Status`), as for `.map` |
| A system of the operator claims a bean outside its use list | `.inject_resources` in the operator's `setup` | `PipelineError<4>`, as in any module |

`PipelineError<14>` is a status: the applied bean's state says whether it can stand without a slot (`NoState` is `Valid`, a kept or computed state is the error), and the step requires `OpOk`. Its exact carrier is an implementation choice that was not compiled; the candidates are an associated type on `StateValue` beside `Scan`, or a `Status` on `ChildDesc`.

## Declaration

No new macro in `ph_beans`. An operator is declared by `impl_bean!` as it is:

```rust
impl_bean!(
    name = Fade,
    provides = (),
    injects = (Visual::MUT, Out::MUT),
    state = NoState,
);
```

The derive passes those arguments:

```rust
#[derive(Default, Bean)]
#[config(type = operator)]
#[inject(Visual::MUT, Out::MUT)]
struct Fade;
```

- **`type = operator`** sets `provides = ()` and `state = NoState`. The derive refuses `#[provide(…)]` and `state = …` beside it, with a message that names the rule. The `[bean]` of the sketch (`operator[bean]`) is not given a meaning here; the owner dropped it.
- **`Bean` replaces `Module` as the derive name.** The derive already declares every kind of bean: in `tests/crates/ph_derive/cases.rs` it declares plain beans with a state and no pipeline. `type = operator` is a kind of one derive; a module is any bean with `Setup`. `ph_derive` is new and only the tests use it, so the rename is cheap now.
- **`#[use(…)]` does not parse.** On the pinned toolchain (1.100.0) the compiler answers `expected identifier, found keyword use`. `#[r#use(…)]` parses and works as a derive helper attribute, and is not something to ask a user to write. The use list is `BeanInfo::Injects`, the fact `#[inject(…)]` already declares, so the proposal is to keep **`#[inject(…)]`**. If a separate word is wanted, `#[uses(…)]` parses and would map to the same `injects` argument.
- The derive emits only the meta traits (`design.md`, "Derive — only meta traits"). The pipeline is the author's `impl Operator`.

The host lists its operators beside its beans:

```rust
#[derive(Default, Bean)]
#[provide(Visual::MUT)]
#[inject(Out::MUT)]
#[operators(Fade, Paint)]
struct App;
```

`impl_bean!` takes them as one more argument by name, `operators = (Fade, Paint)`, optional like `generics`, and writes one `Applies` impl each. An operator may declare operators too: it is a bean with a pipeline.

An operator that filters on events names its registry by hand, as a module does: `impl EventReg for Fade { type Reg = Events; }`. Events stay hand-written.

## Real cases

The cases are written in the proposed syntax. In each, the author writes a trait under `#[alias]` and a bean calls it by name in `setup`. Every case, and every mistake, ran in the final form of the scratch prototype, with `#[alias]` in a copy of `ph_derive`. One host applied its operator with `.apply` instead. Two stand-ins remained: `#[derive(Module)]` with `#[config(type = module)]` in place of `#[derive(Bean)]` with `#[config(type = operator)]`, and `impl Applies<O> for Host {}` in place of `#[operators(O)]`.

The beans the cases share:

```rust
#[derive(Default, Property)]
#[primitive(tracked = true)]
struct Alpha(u32);

#[derive(Default, Property)]
struct Num(u32);

#[derive(Default, Bean)]
#[config(state = Persist<Alpha>)]
struct Visual;

#[derive(Default, Bean)]
#[config(state = Persist<Num>)]
struct Out;
```

### Case 1: one operator, two modules

```rust
#[derive(Default, Bean)]
#[config(type = operator)]
#[inject(Visual::MUT, Out::MUT)]
struct Fade;

fn fade(args: (&mut Alpha, &mut Num)) {
    let (alpha, out) = args;
    alpha.0 += 1;
    out.0 += alpha.0;
}

impl Operator for Fade {
    fn setup(self) -> impl Tick<Self> {
        Self::query().inject_resources(*Visual::MUT & *Out::MUT).map(fade).build()
    }
}

/// The author's trait: it gives the operator its name.
#[alias]
pub trait DoFade {
    fn fade(self) -> Fade {
        Fade
    }
}

/// Provides `Visual`, injects `Out`. It has no slot for `Fade`.
#[derive(Default, Bean)]
#[provide(Visual::MUT)]
#[inject(Out::MUT)]
#[operators(Fade)]
struct App;

impl Setup for App {
    fn setup(self) -> impl Tick<Self> {
        // `Fade` writes: the second one waits on what the first wrote.
        Self::query().fade().filter(Visual::MUT).fade().build()
    }
}

/// Holds the same two beans in another order, both as provides.
#[derive(Default, Bean)]
#[provide(Out::MUT, Visual::MUT)]
#[operators(Fade)]
struct Other;

fn check(out: &mut Num) {
    assert_eq!(out.0, 1);
}

impl Setup for Other {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .fade()
            .filter(Visual::MUT)
            .inject_resources(*Out::MUT)
            .map(check)
            .build()
    }
}

#[test]
fn an_operator_runs_in_every_module_that_holds_what_it_uses() {
    let mut out = Slot::new(Out, Persist::new(Num(0)));
    let mut instance = App::init(&mut out);
    App::emit((), &mut instance, &mut out);
    // Applied twice: alpha is 1, then 2.
    assert_eq!(out.state.0, 3);

    let mut other = Other::init(());
    Other::emit((), &mut other, ());
}
```

Observed in the prototype: `out` is 3 after one emit of `App`; `check` passes in `Other`. Without the `.filter(Visual::MUT)` both modules are refused with `FilterError<2>`: `App` on the second `.fade()`, `Other` on `.inject_resources`. The built pipeline of `App` is zero-sized. The assembly was read on an earlier form of the prototype, before the step changed the live claim and with no wait between the two operators: two emits folded to one `add w8, w8, #10`, the applied systems inlined with no call. It was not read again for the pipeline above, which has a scan between them.

The operator alone, as a module is tested alone:

```rust
#[test]
fn an_operator_is_tested_without_a_host() {
    let mut visual = Slot::new(Visual, Persist::new(Alpha(0)));
    let mut out = Slot::new(Out, Persist::new(Num(0)));
    let mut instance = Fade::init((&mut visual, &mut out));
    Fade::emit((), &mut instance, (&mut visual, &mut out));
    Fade::emit((), &mut instance, (&mut visual, &mut out));
    assert_eq!(out.state.0, 3);
}
```

### Case 2: the operator's filters stay inside it, its writes are seen after it

`Frame` and `Resize` are events of one registry `Events`, declared by hand (`EventInfo`, `SlotOf`). The trait `DoFade` is the one of case 1.

```rust
#[derive(Default, Bean)]
#[config(type = operator)]
#[inject(Visual::MUT, Out::MUT)]
struct Fade;

impl EventReg for Fade {
    type Reg = Events;
}

fn fade(args: (&mut Alpha, &mut Num)) {
    args.0.0 += 1;
}

fn count(out: &mut Num) {
    out.0 += 1;
}

impl Operator for Fade {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .filter(Frame::ON)
            .inject_resources(*Visual::MUT & *Out::MUT)
            .map(fade)
            .filter(Visual::MUT)
            .inject_resources(*Out::MUT)
            .map(count)
            .build()
    }
}

#[derive(Default, Bean)]
#[provide(Visual::MUT)]
#[inject(Out::MUT)]
#[operators(Fade)]
struct App;

impl EventReg for App {
    type Reg = Events;
}

fn after(out: &mut Num) {
    out.0 += 100;
}

impl Setup for App {
    fn setup(self) -> impl Tick<Self> {
        // The wait is a scan of `Visual`: `after` runs when the operator wrote it.
        Self::query()
            .fade()
            .filter(Visual::MUT)
            .inject_resources(*Out::MUT)
            .map(after)
            .build()
    }
}

#[test]
fn a_host_waits_on_what_an_operator_wrote() {
    let mut out = Slot::new(Out, Persist::new(Num(0)));
    let mut instance = App::init(&mut out);

    App::emit(Frame::ON, &mut instance, &mut out);
    assert_eq!(out.state.0, 101); // fade, count, then after

    App::emit(Resize::ON, &mut instance, &mut out);
    assert_eq!(out.state.0, 101); // the operator is skipped: nothing was written

    App::emit(Frame::ON, &mut instance, &mut out);
    assert_eq!(out.state.0, 202);
}
```

Observed in the prototype: 101, 101, 202. The host's filter names no event, and it still compiles and runs on `Frame`: the operator's `Frame::ON` and its scan did not become the host's filter. The two scans of `Visual`, one inside the operator and one in the host, each keep their own cursor in the root instance.

### Case 3: the mistakes

An operator that is not declared:

```rust
/// Holds what `Fade` uses, and does not declare it.
#[derive(Default, Bean)]
#[provide(Visual::MUT, Out::MUT)]
struct Silent;

impl Setup for Silent {
    fn setup(self) -> impl Tick<Self> {
        Self::query().fade().build()
    }
}
```

The error of the prototype, on the `.fade()` call:

```text
error[E0277]: `Fade` is not among the operators of `Silent`: Descriptor::Status = `PipelineError<15>`
   |
   |         Self::query().fade().build()
   |                       ^^^^ `Fade` is not among the operators of `Silent`
```

An operator declared on a bean that does not hold what it uses:

```rust
/// Does not hold `Out`, which `Fade` uses.
#[derive(Default, Bean)]
#[provide(Visual::MUT)]
#[operators(Fade)]
struct Bare;
```

The error is at the declaration, with no `setup` written: ``Descriptor::Status = `PipelineError<4>` `` and the note "`Bare` cannot lend this claim". In the prototype the declaration was the hand-written `impl Applies<Fade> for Bare {}`, and the error stood on that line.

As `ErrorTester` probes the first case asserts `PipelineError<15>` and "is not among the operators", the second asserts `PipelineError<4>`.

### Case 4: the modifiers

```rust
/// Reads `Visual`, writes `Out`.
#[derive(Default, Bean)]
#[config(type = operator)]
#[inject(Visual::T, Out::MUT)]
struct Show;

/// Writes `Visual`.
#[derive(Default, Bean)]
#[config(type = operator)]
#[inject(Visual::MUT)]
struct Paint;

/// One trait may name several operators.
#[alias]
pub trait Draw {
    fn paint(self) -> Paint {
        Paint
    }

    fn show(self) -> Show {
        Show
    }
}

/// Holds `Visual` under `MUT`: the writer fits, and so does the reader.
#[derive(Default, Bean)]
#[provide(Visual::MUT)]
#[inject(Out::MUT)]
#[operators(Paint, Show)]
struct Wide;

impl Setup for Wide {
    fn setup(self) -> impl Tick<Self> {
        Self::query().paint().filter(Visual::MUT).show().build()
    }
}

/// Holds `Visual` under `T`: only the reader fits.
#[derive(Default, Bean)]
#[provide(Visual::T)]
#[inject(Out::MUT)]
#[operators(Show)] // `Paint` in this list is `PipelineError<4>`
struct Narrow;

impl Setup for Narrow {
    fn setup(self) -> impl Tick<Self> {
        Self::query().show().build()
    }
}
```

Observed in the prototype: `Wide` and `Narrow` build and run (`paint` writes 1, `show` adds 2 to `Out`; under `Narrow` it adds 1). A module that provides `Visual::T`, or injects it as `Visual::T`, and declares `Paint` is refused with `PipelineError<4>` at the declaration.

### Case 5: an operator decides what may follow it

`Peek` is an operator that uses `Visual::T` only, and `Draw` has a method `peek` for it.

```rust
impl Setup for App {
    fn setup(self) -> impl Tick<Self> {
        // Two readers in a row, the writer, a wait on what it wrote, a reader.
        Self::query()
            .peek()
            .peek()
            .paint()
            .filter(Visual::MUT)
            .show()
            .build()
    }
}

impl Setup for NoWait {
    fn setup(self) -> impl Tick<Self> {
        Self::query().paint().show().build()
    }
}
```

Observed in the prototype: `App` builds and runs. `NoWait` is refused on `.show()`:

```text
error[E0277]: pipeline not ready: Descriptor::Status = `FilterError<2>`
   |
   |         Self::query().paint().show().build()
   |                               ^^^^ fix Descriptor::Status
```

### Case 6: after an operator the host is back under its own filter

```rust
/// Reads `Visual` under a filter of its own.
#[derive(Default, Bean)]
#[config(type = operator)]
#[inject(Visual::T)]
struct Probe;

impl EventReg for Probe {
    type Reg = Events;
}

fn probe(_alpha: &Alpha) {
    panic!("the host is under `Frame`: `Resize` does not reach the operator");
}

impl Operator for Probe {
    fn setup(self) -> impl Tick<Self> {
        Self::query().filter(Resize::ON).inject_resources(*Visual::T).map(probe).build()
    }
}

#[alias]
pub trait DoProbe {
    fn probe(self) -> Probe {
        Probe
    }
}

#[derive(Default, Bean)]
#[provide(Visual::MUT)]
#[inject(Out::MUT)]
#[operators(Probe)]
struct App;

impl EventReg for App {
    type Reg = Events;
}

fn after(out: &mut Num) {
    out.0 += 100;
}

impl Setup for App {
    fn setup(self) -> impl Tick<Self> {
        Self::query().filter(Frame::ON).probe().inject_resources(*Out::MUT).map(after).build()
    }
}

#[test]
fn after_an_operator_the_host_is_under_the_filter_it_had() {
    let mut out = Slot::new(Out, Persist::new(Num(0)));
    let mut instance = App::init(&mut out);

    App::emit(Frame::ON, &mut instance, &mut out);
    assert_eq!(out.state.0, 100); // `after` ran under `Frame`, not under `Resize`

    App::emit(Resize::ON, &mut instance, &mut out);
    assert_eq!(out.state.0, 100);

    App::emit(Frame::ON, &mut instance, &mut out);
    assert_eq!(out.state.0, 200);
}
```

Observed in the prototype: 100, 100, 200. If the operator's `Resize::ON` had reached the host, `after` would have run on `Resize` and not on `Frame`: 0, 100, 100.

### Case 7: an operator with an argument

```rust
/// Writes `Visual` under the filter its host names.
#[derive(Bean)]
#[config(type = operator)]
#[inject(Visual::MUT)]
pub struct PaintOn<F: 'static> {
    _markers: PhantomData<F>,
}

#[alias]
pub trait DoPaintOn {
    fn paint_on<F: 'static>(self, _filter: F) -> PaintOn<F> {
        PaintOn::default()
    }
}

impl Operator for PaintOn<On<Frame, ()>> {
    fn setup(self) -> impl Tick<Self> {
        Self::query().filter(Frame::ON).inject_resources(*Visual::MUT).map(paint).build()
    }
}

#[derive(Default, Bean)]
#[provide(Visual::MUT)]
#[operators(PaintOn<On<Frame, ()>>)]
struct App;

impl Setup for App {
    fn setup(self) -> impl Tick<Self> {
        Self::query().paint_on(Frame::ON).build()
    }
}
```

Observed in the prototype: an emit of `Frame` runs `paint` once, an emit of `Resize` does not run it. The bean declares the operator with its argument (`PaintOn<On<Frame, ()>>`); another argument is another operator, and is refused until it is declared.

The second mistake to cover is an operator declared with a state, applied by a module: `PipelineError<14>` once that status exists.

## Rejected: an inline fragment

The other reading of the sketch: `do_something` continues the host's own chain, and its steps become entries of the host. It was tried against the real crate.

```rust
// Generics: `I` tip, `M` after the filter, `N` after the claim.
impl<I, M, N> Inline for I
where
    I: FilterStep<Mut<Visual>, Out = M>,
    M: InjectResourcesStep<Uses, Out = N>,
    N: MapStep<FadeFn>,
{
    type Out = N::Out;
    …
}
```

- **A system has no name.** The return type must spell every step, and the type of a function item cannot be written. It compiles only with the system as a function pointer (`for<'a> fn((&'a mut Alpha, &'a mut Num))`). The built pipeline is then 8 bytes instead of zero, and a direct call rests on the optimiser. `impl Trait` as the return type compiles but ends the chain: the next step cannot be called on an opaque tip.
- **The scope leaks.** A `.filter` inside the fragment closes the host's block, so the host's systems after the call stand under the operator's last filter. That is an accident of how the fragment was written, not a declared effect, and no step restores a scope. In the proposed model the effect on the host is read from the operator's descriptor.
- **The host pays per system.** Each use adds the fragment's entries to the host's tip type and to its sixteen.

Making it work would need systems named by types (a library trait in place of the `Fn` bound of `.map`) and a scope-restoring step. Neither is needed by the proposed model.

## Limits

These come from the mechanism the operator shares with a child. None is new.

| Limit | Source |
| --- | --- |
| A use list holds at most two beans, until the inject limit is lifted (step 0 of the order below). | `impl_bean!` takes none, one or two injects (`OfInject<0>` / `<1>`). |
| An operator cannot use the state of its host module itself. | `design-plan.md`, "Out of this track": a child cannot inject its parent itself. |
| An operator's filter cannot ask a filter bean (`X::T`). | A bean that is asked is provided by the pipeline's own module, and an operator provides nothing. A scan (`X::MUT`) of a used bean works. |
| `.emit` inside an operator does not let the host `defer` that path. | The descriptor of a child's entry carries its scans, not its declared emits. |
| Nothing checks that the operator and its host name one event registry. | The same holds for `.forward`: each bean writes its own `EventReg`. |
| After an operator that writes, the next operator or claim needs a wait, even for an unrelated bean. | `InjectDesc`: a live `Mut` refuses every replacement (`FilterError<2>`). The only wait is a scan, so the bean waited on has a tracked state. |

## What changes, in order

Each item is one change on one crate (rule 9). Nothing in the list changes a frozen shape: `BeanInfo`, `EventInfo`, `Get`, `Mut` and `Marker` stay as they are.

0. **`ph_beans`: the inject limit, first.** The owner decided it comes before the operator. `impl_bean!` takes none, one or two injects (`OfInject<0>` / `<1>`), so a use list holds two beans; this change lets a bean inject more. It is a change of its own, with its own cases, and nothing in it is about operators.
1. **`ph_beans`: the step. Done.** Measured by instructions of `rustc`: the library costs 2.6% more to check, the existing pipelines 0.2% to 0.3%. `.map` and `.apply` store their entry through one push (`PushLeaf`), which replaces `PushMap` (rule 23). The entry `Applied<O, B>` is also the operator read as a child with no slot, so `Child` is implemented for it and no second wrapper type exists; its `Steps` reads the constant of `Forward<O, B>`. A struct with a state or a provide is refused on the step as a type mismatch (`E0271`) until step 2 gives it a status. `query/operator.rs` with `Operator`, its blanket `Setup`, `Applies<O>`, `ApplyStep<O>`, the config `SetApply<O>`, its seal, the entry, and the inherent `.apply`; the `operators` argument of `impl_bean!`. `Operator`, `Applies` and `ApplyStep` are exported from `lib.rs`; no step trait is exported today. The entry is run by the existing walk. Tests are real cases declared with `impl_bean!`, an `ErrorTester` probe for case 3, and an asm probe beside PERF-1 (an applied system is a direct call).
2. **`ph_beans`: the statuses. Done.** Code 14 is a status read on the step: `StateValue::Slotless` (the associated type the owner approved) is `Valid` for `NoState` only, and the provides of the applied bean are read through the shared type map with a strategy that refuses every entry (`Unprovided`). Code 15 landed with step 1. `PipelineError<14>` "not an operator" and `PipelineError<15>` "operator not declared", their rows in `docs/errors.md`, and their probes.
3. **`ph_beans`: the guide. Done.** Section 8c of `docs/guide.md`; the probe row in `docs/performance.md`.
4. **`ph_derive`: the kind and the list. Done.** `syn` with the `full` feature, which `#[alias]` needs to parse a trait, takes a clean build of `ph_derive` from 1.73 s to 1.94 s. `#[alias]` also refuses a method that borrows the pipeline (`&self`) and a trait with generic parameters of its own. The cases are in `tests/crates/ph_derive/operators.rs`. `type = operator`, the refusals beside it, `#[operators(…)]`, the attribute `#[alias]`, and the rename `Module` → `Bean`. The cases of this document become `tests/crates/ph_derive/cases.rs`.
5. **`design.md`**, its own change. **Done.** Rule 13 was edited with it, for the widened `AddItem`. The change: the operator row in "Derive — only meta traits", the words of "Shape (query operators)", and `.apply` beside `.forward`.
6. **`AGENTS.md`**, its own change (rule 8), only if the repository layout or a numbered rule is touched. Nothing here requires it.

Build cost, measured on a generated project (100 to 300 modules, up to 16 steps each, 16 to 64 operators), new solver, instructions of `rustc`:

| What | Cost |
| --- | ---: |
| any builder step (`.map`, `.filter`, `.inject_resources`) | about 10.5M |
| `.apply` of an operator already applied in the crate | 14.1M |
| `.apply` of an operator applied for the first time | 17.8M |
| declaring an operator on a bean (`Applies`) | 0.6M |
| defining an operator (its own pipeline of three steps) | 39M, once |

The cost is linear in the number of modules and steps and does not depend on how many operators exist: 300 modules with 16 `.apply` each take 8.8 s to type-check, the same modules with 16 `.map` each 5.8 s. `.build()` adds nothing per entry, and the five checks of the step are 0.5M to 0.8M each.

An operator is dear because a step is dear. The compiler spends the time in the trait solver, normalizing projections: a step is a chain of nested traits (the step trait, `ApplyPatch`, `CtxConfig`, the seal, the push), and each hop is a goal and a projection over the whole tip type. `.map` written as one direct impl on the concrete tip costs 5.5M in place of 10.5M, with every test passing. That form drops the config of rules 5 and 9, so it is the owner's decision; it is not in the crate.

## Verified

Compiled on the pinned toolchain (1.100.0, stable), outside the repository. The prototype and the probes are in the shared notes folder of this group of sessions (`operators-prototype/`).

| Claim | How |
| --- | --- |
| `#[use(…)]` is refused; `#[r#use(…)]` and `#[uses(…)]` work as derive helper attributes | `rustc` and a scratch derive |
| A stateless bean with a pipeline and two injects already runs as a child today, through `.forward`, when the host provides it | the real crate, unchanged |
| The step traits are not exported, and have no `Sized` supertrait | the real crate |
| The named trait written by its author under `#[alias]`, the attribute in a copy of `ph_derive`: every case builds and runs with it, one host with `.apply`, and an operator with an argument (case 7); every refusal is `E0277` on the call with its code: "`Fade` is not among the operators of `Silent`" with `PipelineError<15>`, `FilterError<2>` on a call after a writer | the final prototype, all cases |
| Other forms that were tried: a hand-written trait with the step as its supertrait and no `where` is refused as `E0599` with one message for every cause; turning a missed wait into the status of the pipeline moves its error to `impl Tick<Self>` of `setup`; the trait generated from the operator's derive (`alias = Trait::method`) works and has no place for arguments | earlier forms of the prototype |
| `.apply(O)` with no provide slot: cases 1 to 5 on earlier forms, the operator alone, two hosts with different layouts, a scan inside the operator, the zero-sized pipeline, the folded assembly | a copy of the crate with a prototype of the step (about 160 lines; it reuses `Child`, `WalkStrategy::enter`, `Drive::pass`, `Lease`, `Whole`, `Room`, `PushEntry`) |
| The modifier rule: a host under `MUT` lends to a `T` or `MUT` use, a host under `T` only to a `T` use; the refusal is `PipelineError<4>` on the step once the step requires `Claim::Reach: OpOk` (without it the refusal is late and has no code) | the prototype, case 4 |
| The operator changes the host's context: its use list becomes the live claim, a writer refuses the next step with `FilterError<2>` until a wait, readers follow each other freely | the prototype, cases 1, 2 and 5 |
| An operator works only where it is declared: `B: Applies<O>` on the step refuses an undeclared one with the proposed `PipelineError<15>` on the call; an impl of `Applies` for a bean that cannot lend the use list is refused at the impl with `PipelineError<4>` | the prototype, with `impl Applies<O> for Host {}` written by hand |
| After an operator the host is under the filter it had before it: the operator's own filters do not reach the systems placed after it, with no declaration | the final prototype, case 6 |
| `Operator` is implemented on a plain struct with no generic parameter (one item, `fn setup`); one blanket impl makes it a `Setup`; a module's own `impl Setup` stands beside it in the same crate; the operator runs alone through `Run` | the prototype, case 6 |
| An inline fragment compiles only with a function pointer, stores 8 bytes, and leaves the host under its filter | a copy of the crate with the step traits exported |

Reasoning only, not compiled or measured:

- `PipelineError<14>` and where its status is carried; moving that check and the `Default` check off the step.
- A generic operator struct (`impl<const K: u8> Operator for Kit<K>`).
- `#[alias]` on anything but the cases here: a trait with supertraits, with generic parameters of its own, or with items that are not methods. The prototype refuses a non-method item and was not tried on the rest.
- The derive: the name `Bean`, the refusals beside `type = operator`, `#[operators(…)]`, and the `operators` argument of `impl_bean!`. The cases ran with the name `Module`, with `type = operator` in a copy of the derive, and with the `Applies` impls written by hand.
- The rule-clean form of the entry. The prototype wraps the operator in a second type to reuse `Child`, and its `Steps` impl repeats the one of `Forward`. One entry type for both `.forward` and `.apply` would be better under rule 23; whether `ChildDesc` can describe "no slot" without an overlap of blanket impls was not tried.
- Build time, on either solver. Nothing was measured under `-Znext-solver`.
- The crate's own tests were not run against the prototype.
- Every row of the derivation table, and the row of `.emit` in particular.

## Decided by the owner

- The attribute `#[alias]` of `ph_derive` is allowed (rule 6). The build time of `ph_derive` with the `full` feature of `syn` is measured before it lands.
- An operator that is not in `#[operators(…)]` of the bean is not applied, and the error says that the operator is not among the operators.
- An operator is applied in two ways, `.apply(Fade)` or a named trait, and both report their errors on the call.
- The named trait is written by the author of the operator, because its methods may need arguments; the derive of the operator does not generate it. This replaces the decision to generate it from `alias = Trait::method`.
- The limit of two injects is lifted before the operator is implemented.
- An operator is sealed: it has a pipeline of its own with its own `.build()`, and stands in its host as one entry. Its steps do not join the host's chain.
- An operator fits any bean that holds the beans of its use list, with the modifiers checked: a bean under `MUT` lends to a `T` or a `MUT` use, a bean under `T` only to a `T` use.
- An operator changes the context of the bean after it is applied, so it affects the errors and the operators after it.
- An operator works only after the bean declares it: `#[operators(A, B, C)]`.
- The declaration is carried by the trait `Applies<O>`, one impl per operator. `BeanInfo` gets no `Operators` list.
- An operator is called by name through a trait of its own (`.fade()`), with no `where` for the user to write.
- `Operator` is implemented on the ordinary struct of the operator, by a simple impl; generic parameters are not required.
- After an operator the host returns to the filter that was used before the operator. The operator declares no filter: no associated type in `impl Operator`, no separate build struct. This replaces the earlier decisions about `Leaves`, `Keep`, `Scope<F>`, `OperatorBuilt` and the `Operates` flag.
- An operator changes the live claim of its host. Its status does not pass: the operator has a build of its own.
- The step is `.apply(Fade)`; `.forward` is not extended.
- The derive is `Bean`, in place of `Module`, with no alias. The kind is written `type = operator`; the `[bean]` of the sketch is dropped.
- The use list is written `#[inject(…)]`.
- Approved under rules 14 and 19: the public traits `Operator`, `ApplyStep` and `Applies`; the blanket impl of `Setup` for every `Operator`;  the `operators` argument of `impl_bean!`; a new public entry type; the codes `PipelineError<14>` and `PipelineError<15>`; one associated type on `StateValue` or `ChildDesc` to carry code 14, chosen during implementation.
- The wait rule stays as `InjectDesc` has it. Whether `.forward` changes the context as `.apply` does is decided in its own change.
- The derivation table is accepted: the five existing steps are not rewritten as derived operators.
- Reading the host's own state, and `.emit` inside an operator, wait for a real case.
- The method of `Operator` is named `setup`.
- `design.md` is edited once, as its own change: the operator kind in "Derive — only meta traits", "tip" and "step" in "Shape (query operators)", and `.apply` beside `.forward` in "Setup and per-module tick". Proxy is untouched.

## Open questions

None. Every question this document raised is answered in "Decided by the owner".
