# `ph_beans` API guide

This guide has two parts. Part 1 is the API that exists in the crate today,
written with manual impls; its full example (section 9) was compiled and run
against the library. Part 2 is the planned `ph_derive` form of the same
declarations; **none of Part 2 is implemented**. Section 13 is the
descriptor of a bean as an inject, which exists. Section 14 lists what is
missing.

Error codes are in [`errors.md`](errors.md), performance requirements in
[`performance.md`](performance.md), the design rules in
[`sdd/design.md`](sdd/design.md).

## Part 1 — the API today

### 1. Beans and state

A bean is a zero-sized type. Its data is its state, `BeanInfo::State`. A
state holds a property: a named type, often a newtype, not a raw value.

```rust
#[derive(Default)]
struct Id;

#[derive(Default)]
struct Count(u8);

impl Property for Count {
    type Value = u8;
    type Kind = Primitive;
    type Track = No;

    fn get_value(&self) -> &u8 { &self.0 }
    fn set_value(&mut self, value: u8) { self.0 = value; }
}

impl BeanInfo for Id {
    type Provides = ();
    type Injects = ();
    type Beans = ();
    type State = Persist<Count>;
}

```

- `Property::Value` is what the property holds, a `PropertyValue`. That
  trait is sealed: the primitives (`bool`, `char`, the integers, `f32`,
  `f64`), `EventBuf`, and arrays of 1 to 4 of them, nested. A vector is
  `[f32; 3]`, a matrix `[[f32; 4]; 4]`.
- `Property::Kind` is `Primitive`: plain data. A bean that owns something
  outside itself is a resource: its property is the handle (section 7a).
- `Property::Track` is `Yes` or `No`. With `Yes`, `Persist` counts the
  writes beside the value: every `&mut` lend (`*Id::MUT`, `value_mut`; it
  is the one way to write a kept state). `Id::MUT` in a filter scans these changes (section 3). With
  `No` the count is zero-sized.
- A raw value in a state (`Persist<u8>`) is `PipelineError<11>`.
- A state holds one property for now.
- `impl_property!` implements it for a newtype, and `#[derive(Property)]`
  with `#[primitive(tracked = …)]` in `ph_derive` expands to that macro.

A bean a module provides needs `Default`, and so does its state: the module
creates both when it makes an instance (`PipelineError<3>`).

Every state goes through the trait `StateValue`; a state that is kept also
implements `StateValueMut`. A bean names its state with one of three types:

| `type State = …` | Meaning | Traits |
| --- | --- | --- |
| `Persist<T>` | the property is kept in the instance; the init function makes it once | `StateValue`, `StateValueMut` |
| `Virtual<T>` | the property is computed on every read; nothing is kept | `StateValue` |
| `NoState` | the bean owns no state | `StateValue` |

- `T` is a property in both. `Persist<T>` is a wrapper that holds the `T`.
  A slot holds the wrapper: `Slot::new(Keys, Persist::new(Count(0)))`, and
  `*slot.state` is the property.
- A system still takes `&T` / `&mut T` for `*Id::T` / `*Id::MUT`.
- With `Virtual<T>` the init function returns `T`. It does not run when the
  instance is made; it runs on every read of the value. The state is
  read-only: a system cannot claim it.
- Only the library makes `NoState`. A module with any other state takes an
  init function. `()` is not a `PropertyValue`, so there is no empty
  property to stand in for `NoState`.
- A tracked property (`Track = Yes`) in a `Persist` is what a filter can
  scan. A `Virtual` state is never written, so it has nothing to scan.

### 2. Modules: provides and injects

```rust
impl BeanInfo for App {
    type Provides = (Get<Id>, Mut<Keys>, Mut<Update>);
    type Injects = ();
    type Beans = (Get<Id>, Mut<Keys>, Mut<Update>); // Provides, then Injects
    type State = Persist<Count>;
}

impl At<Id> for App { type Ix = Ix<0>; }
impl At<Keys> for App { type Ix = Ix<1>; }
impl At<Update> for App { type Ix = Ix<2>; }
```

- `Provides` lists the beans the module owns, each under its marker:
  `Get<Id>` or `Mut<Id>`. A bean with no marker is `PipelineError<5>`. It is
  always a list: one provide is `(Get<Id>,)`.
- The marker says who may change the bean. Under `Get<Id>` the bean is made
  by `init` and never changes: a system of the module that claims `Id::MUT`
  or `*Id::MUT` is `PipelineError<4>`, and a child injects it only as shared.
  `Mut<Id>` can be taken shared or exclusive, by the module's systems and by a
  child (`FromParent`).
- `Injects` lists what its caller lends: `Get<P>` (shared) or `Mut<P>`
  (exclusive).
- `Beans` is `Provides` followed by `Injects`. One `At<P>` impl per bean gives
  its position there.
- A module holds at most 4 beans, 3 when it has injects.

### 3. Events

An event is a bean with `EventInfo`. `Parents` names the events it nests under.

```rust
impl EventInfo for Update { type Parents = (); type Reg = Events; type Slot = Bit<0>; }
impl EventInfo for Draw { type Parents = Update; type Reg = Events; type Slot = Bit<1>; }
```

- `Update::ON` is the event. `Update::ON[Draw::ON]` is `Draw` under `Update`;
  the outer event must be in the inner event's `Parents` (`FilterError<1>`).
- Filters combine with `&`, `|` and `!`.
- A bean named in a filter is a **filter bean**: `Update::ON[Alive::T]` runs
  the systems under `Update` only while `Alive` is `true`. Its state holds
  a property with `Value = bool` that implements `Filter`
  (`impl Filter for Alive {}`); the filter reads its value. Being a filter
  is declared, not inferred from `bool`. `Virtual<Alive>` is computed from
  its injects on every read, `Persist<Alive>` is a flag a system sets. No
  operator is added for it: the filter bean is a bean the module provides,
  with `Setup`, and its init function makes the value.
- The systems placed under one `.filter` are a **block**. The filter of a
  block is tested once, when the walk reaches the block; its systems then
  run with no further test. This holds for any filter. Events are decided
  at build time for the whole block: a miss removes it from the code, a
  hit leaves direct calls. A filter that asks a bean is read once.
- A filter changes nothing but the cursors of the beans it scans: a filter bean is
  read-only (see below), and state is changed by systems.
- A filter bean is read exactly once each time the walk reaches its block.
  A block with no system under it is not stored, so its filter is not
  read.
- `&` and `|` read both sides, as the Rust operators do; a read does not
  depend on the value of the filter beside it. An event still gates what
  stands under it: `Update::ON[Alive::T]` does not read `Alive` when
  `Update` was not emitted.
- A deferred event does not read the filter of a block it has nothing to
  run in: one whose systems its direct emit already ran and that holds no
  child.
- A bean named in a filter is made by `init` like a forwarded child, once,
  at its first naming: a kept filter starts with what its init function
  returns.
- A filter is a check at one point of the flow, like `if`: the systems
  under it run because it passed there. A system that then changes what
  the filter reads does not make it false for the systems after it. To
  check again, write `.filter(...)` again: that is a new block.
- A filter bean named with `T` is read-only, as a child under
  `.forward(P::T)` is: it provides nothing under `Mut` and injects nothing
  for writing. Reading it changes nothing, so the order of `A::T & B::T`
  does not matter.
- `X::MUT` in a filter is a scan of the changes of `X`: it passes when `X`
  was written since a scan last looked. The bean keeps one cursor, beside
  its count of writes: the first scan that reaches a change takes it, and
  another scan of `X`, in this module or in a child, does not see it. A
  scan before the write in the flow sees it at the next emit, if no scan
  after the write took it. A scan under an event that is not emitted
  leaves the cursor until its event comes. `X` is a bean the module holds
  under `Mut`, its own or injected, whose state is `Persist<P>` with a
  tracked property (`P::Track = Yes`): the scan moves the cursor. A scan
  also waits: it releases a live exclusive claim. An instance keeps
  nothing for its scans.
- A bean in a filter whose property is not a `Filter`, that the module
  does not provide, or that is named with `T` and is not read-only, is
  `PipelineError<10>`. So is a scan of a bean that is not the module's or
  whose state does not hold a tracked property.

### 4. The registry of emit bits

Each event takes one bit of a registry. The registry is any type; the app
states the owner of each slot once.

```rust
struct Events;
impl SlotOf<Events> for Bit<0> { type Owner = Update; }
impl EventReg for App { type Reg = Events; }
```

- A registry has 128 bits (`EmitMask::BITS`).
- Two owners of one slot are rejected by the compiler (`E0119`); a slot owned
  by another event is `E0271`; a slot with no owner is `FilterError<5>`.
- A module names its registry with `EventReg`. An event outside it, or a path
  over two registries, is `FilterError<4>`. A module with no events needs no
  `EventReg`.

### 5. Claims and systems

A system is a plain function with no captures. It takes the view of the claim
that is live at its `.map` call; with no claim it takes `()`.

| Claim | View |
| --- | --- |
| `Id::T` | `&Id` — the bean |
| `Id::MUT` | `&mut Id` |
| `*Id::T` | `&Id::State` — the state |
| `*Id::MUT` | `&mut Id::State` |

Claims join with `&`: `*Id::T & *Keys::MUT` gives `(&Count, &mut Count)`:
the state view is the property. Three
claims give a nested pair. A system never emits and never defers.

### 6. The pipeline

A pipeline starts with `Module::query()` and ends with `.build()`. Every step
changes the type, so a mistake is a build error with a code.

| Step | What it does |
| --- | --- |
| `.inject_resources(claim)` | sets the claim for the systems that follow |
| `.init_state(fn)` | stores the init function; its result is the module state |
| `.try_init_state(fn)` | the same for an init function that can fail: it returns `Result<_, ErrorCode>` |
| `.filter(path)` | opens a block: the systems that follow run only while the filter passes |
| `.map(fn)` | one system; at most 16 in a block, and 16 blocks (`PipelineError<2>`) |
| `.emit(path)` | declares an event that can be deferred in this pipeline |
| `.emit_providers()` | declares the event of `Provides = (E,)` |
| `.build()` | seals the pipeline |

- `.init_state` is called once (`PipelineError<1>`). A default state is
  `.init_state(|_| Default::default())`.
- The init function returns the property of the module state, nothing else
  (`PipelineError<9>`): `Count(..)` for `Persist<Count>`. A module with a
  state is not built without it (`NeedInit`).
- `.try_init_state` takes an init function that returns
  `Result<T, ErrorCode>`. `Run::init` returns that code. `.init_state` takes
  one that cannot fail and pays nothing for the other (PERF-2). A
  `Virtual<T>` state takes no `.try_init_state` (`PipelineError<9>`): it is
  computed on every read.
- `.release_state` stores the destroy system of a resource, after
  `.init_state` and once (section 7a).
- A module with `State = NoState` takes no `.init_state`
  (`PipelineError<9>`): it goes from its systems straight to `.build()`.
- A module with `State = Virtual<T>` takes an init function that returns the property `T`
  (`PipelineError<9>` otherwise). It is the function that computes the
  value, so the module is not built without it (`NeedInit`).
- After an exclusive claim, the next `.inject_resources` needs a scan of
  that bean in a filter (`X::MUT`), which waits (`FilterError<2>`).
- `Setup::setup` returns the pipeline as `impl Tick<Self>`.

### 7. Running

A module runs through the trait `Run` (`use ph_beans::Run`), which every
module with `Setup` and `Default` has. `init` makes an instance; `emit`,
`defer` and `value` take it. Each call runs the module's one pipeline: the
one in the body of `Setup::setup`. A pipeline built anywhere else cannot be
run: the calls of `Update` take a key that only the library makes.

```rust
let mut app = App::init(()).expect("init succeeds");                // provided slots, init once, then the children
App::emit(Update::ON, &mut app, ());        // direct: runs now
App::defer(Update::ON[Draw::ON], &mut app); // deferred
```

- `init(injects)` creates the provided beans and states with `Default`, runs
  the init function of the module once over its claim, then the init of
  every forwarded child, in the order of the `.forward` steps. It returns
  `Result<Owned<..>, ErrorCode>`.
- When an init fails, `init` destroys what was made before it and returns
  the code: the blocks of `Destroy` of the module run over the children
  that were made, in the order written, then the destroy system of the
  module (section 7a). The bean that failed made nothing and is passed by.
  Nothing is counted on the path that succeeds: the walk keeps one result.
- `emit(event, &mut instance, injects)` runs the systems whose filter matches
  the event, in pipeline order. The event is a build-time constant: a system
  that does not match is not in the generated code (PERF-1).
- `injects` is what the module injects, lent by the caller for this call: `()`
  with none, `&Slot<P>` for `Get<P>`, `&mut Slot<P>` for `Mut<P>`, a pair for
  two. A `Slot<P>` is a bean and its state:
  `Slot::new(Keys, Persist::new(Count(0)))`.
- `App::value(&mut instance, injects)` reads the module state the way the
  state says: `Persist<T>` gives `&T` from the instance, `Virtual<T>` runs
  the init function over its claim and gives `T`, on every call.
- A module can run several instances. An instance belongs to its module,
  `Owned<State, Provides>`: its state and the nodes of its provided beans,
  and nothing else.
- A pipeline that cannot run (a missing `Default`, a bean it cannot lend)
  reports its code at the `impl Tick<Self>` that `setup` returns.
- `Update::DESC` (`ModuleDesc`) describes the pipeline at build time: what
  `.emit` declares, and whether an emit reads an event buffer.

### 7a. Destroying an instance

A resource is a bean that owns something outside the instance: a device,
a buffer on it. It is declared as any bean. Its state is an ordinary
one: `Persist<P>` of a property that holds the handle. Its pipeline
releases it with `.release_state`, the pair of `.init_state`.

```rust
#[derive(Default, Property)]
struct Handle(u32);

#[derive(Default, Module)]
#[config(state = Persist<Handle>)]
#[provide(Buffer::MUT)]
#[inject(Keys::T)]
struct Gpu;

fn close(device: &mut Handle, keys: &Count) { /* release it */ }

Gpu::query()
    .inject_resources(*Keys::T)
    .init_state(open)
    .release_state(close)
    .forward(Buffer::MUT) // made after the device
    .filter(Destroy::ON)
    .forward(Buffer::MUT) // destroyed before it
    .build()

let gpu = Gpu::init(&keys).expect("init succeeds");
Gpu::destroy(gpu, &keys);
```

- Destroying an instance is an event: `Destroy`. It belongs to the library
  and to no registry, so a module filters on it with or without `EventReg`.
- `Destroy::ON` is a filter, and `.filter(Destroy::ON)` opens a block like
  any other. The block passes when the instance is destroyed, and for no
  emit.
- A `.forward` in the block destroys the child it names, at that place.
  The pipeline writes the order: a child that uses another child is named
  before it. Nothing is destroyed on its own: a child that no block of
  `Destroy` names is not destroyed, and one named twice is destroyed
  twice.
- A `.forward` admits its child to the init part where it first names it,
  in this block too. Name the children in a `.forward` before the block,
  in the order of their init.
- `.release_state(close)` stores the destroy system. It comes after
  `.init_state` and once: before it, or a second time, the call is refused
  (`PipelineError<16>`). Nothing checks that a bean which owns something
  calls it.
- A destroy system takes `&mut` the value of the state, the one
  `.init_state` made, and the view of the claim live at `.release_state`.
  It is a pure function, like a system. It runs after every block of
  `Destroy` of the module: the children are destroyed while the module
  still exists.
- A `.map` in a block of `Destroy` is a system like any other: it takes
  the view of its claim and runs when the instance is destroyed.
- `Run::destroy(instance, injects)` consumes the instance and emits the
  event: the blocks of `Destroy` in the order written, then the destroy
  system. Which entries run is decided at build time: they are direct
  calls (PERF-3).
- A failed init runs the same blocks over the children that were made
  (section 7).
- The compiler does not see an instance that is dropped without `destroy`.
  Its destroy system then does not run.

### 8. Deferred events

`defer` does not run anything. The event waits in the buffer of its scope
event, the outermost event of its path, and runs the next time that event is
emitted, after the event's own systems.

- The scope event keeps the buffer in its state: `type State = Persist<EventBuf>`, or a
  struct that holds an `EventBuf` and implements `DeferState`.
- The module holds the scope event as a bean under `Mut` (`Provides`), with
  its `At` impl.
  Otherwise the declaration is `FilterError<7>`.
- The pipeline declares the path with `.emit(path)`. A `defer` of an
  undeclared path is `FilterError<6>` (reported by `cargo build`, not by
  `cargo check`).
- Deferred events run in the order of the `defer` calls. An event deferred
  twice runs twice. One entry runs the systems of its path: the event and its
  parents.
- A pipeline with no `.emit` reads no buffer.

### 8a. Injecting a trait

A module can inject a bean as a trait instead of a type. Its `Injects` names
the trait; the pipeline and the systems do not change shape.

```rust
trait Painter { fn tint(&mut self, by: u8); }

// What the derive of a `dynamic` trait writes.
impl<'a> DynObject<'a> for dyn Painter {
    type Obj = dyn Painter + 'a;
    fn shared(&'a self) -> &'a Self::Obj { self }
    fn exclusive(&'a mut self) -> &'a mut Self::Obj { self }
}

impl BeanInfo for Ui {
    type Provides = ();
    type Injects = Mut<Dyn<Draw, dyn Painter>>; // #[inject(Draw::MUT as Painter)]
    type Beans = Mut<Dyn<Draw, dyn Painter>>;
    type State = NoState;
}

impl At<Draw> for Ui { type Ix = Ix<0>; }

fn tint(painter: &mut dyn Painter) { painter.tint(5); }

impl Setup for Ui {
    fn setup(self) -> impl Tick<Self> {
        Ui::query()
            .inject_resources(Draw::MUT) // the ordinary claim
            .map(tint)
            .build()
    }
}

let mut draw = Draw(1);
let mut ui = Ui::init(&mut draw).expect("init succeeds");      // `&mut Draw` becomes `&mut dyn Painter` here
Ui::emit((), &mut ui, &mut draw);
```

- The operator knows nothing about `dyn`. The claim is `Draw::T` /
  `Draw::MUT` (or `*Draw::T`); the module's entry for `Draw` decides that the
  system takes the trait object.
- The cast happens at the boundary: the caller passes its concrete value where
  `init` and `emit` expect `&dyn Painter`. Any implementation of the trait
  can be lent.
- A bean injected with `Get` is lent shared: an exclusive claim on it is
  `PipelineError<4>`.
- The concrete type is known at the call, so the call into the trait is
  resolved at build time (asm test `a_dyn_inject_has_no_virtual_call`).
- A system is written the usual way: `fn tint(painter: &mut dyn Painter)`.
  `DynObject` is what makes that possible: it names the trait object for the
  borrow of one call. Its body is the same for every trait.
- `Beans` must list the module's entries exactly: the view of a claim is read
  from the entry at the bean's `At` index.

### 8b. Running a child

A bean a module provides can have its own pipeline. The parent names it with
`.forward`, and the library runs it: a system never emits.

```rust
// Desk provides Panel and the Keys that Panel injects.
impl BeanInfo for Desk {
    type Provides = (Mut<Panel>, Mut<Keys>);
    type Injects = ();
    type Beans = (Mut<Panel>, Mut<Keys>);
    type State = Persist<Count>;
}


impl Setup for Panel { /* its own pipeline; Injects = Mut<Keys> */ }

Desk::query()
    .inject_resources(*Panel::T & *Keys::T)
    .init_state(desk_boot)
    .filter(Update::ON)
    .map(before)          // a system of Desk
    .forward(Panel::MUT)  // the pipeline of Panel, for the same event
    .map(after)
    .build()
```

- `.forward(P::MUT)` sits under the current filter like a system. When the
  filter matches the emitted event, the pipeline of `P` runs for that same
  event; `P`'s own filters decide which of its systems run. A child is not
  reached without this step.
- A deferred event starts at the parent. When it runs, each level forwards
  it to its child with a direct call; the child tests the same path against
  its own filters.
- `.forward` takes several children joined with `&`:
  `.forward(Panel::T & Dock::MUT)`.
- The marker of a `.forward` is the marker of the provide: `P::T` names a
  child provided under `Get`, `P::MUT` a child provided under `Mut`
  (`PipelineError<8>` otherwise). The call site then says what the child
  can do. A child under `Get` changes nothing of its own: every bean it
  provides is under `Get` too (`PipelineError<7>` otherwise), and its
  systems can change only what it injects. A child under `Mut` may change
  its provides. The state of a child is made by its init and no system
  changes it, under either marker. The order written is the order their
  pipelines run in, and the order of their init.
- `Run::init` of the parent runs the parent's own init function first, then
  the init system of every forwarded child: a child is made over a parent
  that exists, and the parent's init sees the start values of its children. A child named by several `.forward` steps is initialised
  once, at the place of the first step that names it; its pipeline runs at
  each step.
- The child's injects are beans of the parent: its provides or its own
  injects. They are lent to the child's init and to its systems.
- The parent keeps a `Nested` for each provide: the bean's slot and what the
  bean owns for its own provides. The whole tree of a module is one value.
- `P` needs `Setup` and `Default`, and is provided under `Mut`. Anything else
  is `PipelineError<6>`.
- The child's systems are inlined into the parent's emit (PERF-1, probe
  `emit_into_child`).

### 8c. Applying an operator

An operator is a bean with a pipeline of its own that a module runs as one
step of its pipeline. The module keeps no slot for it: an operator provides
nothing and keeps no state. Its injects are its use list, the beans of the
module it reads and writes.

```rust
// Fade uses Visual and Out of the module that applies it.
#[derive(Default)]
struct Fade;

impl_bean!(
    name = Fade,
    provides = (),
    injects = (Visual::MUT, Out::MUT),
    state = NoState,
);

fn fade(args: (&mut Alpha, &mut Num)) {
    let (alpha, out) = args;
    alpha.0 += 1;
    out.0 += alpha.0;
}

impl Operator for Fade {
    fn setup(self) -> impl Tick<Self> {
        Self::query()
            .inject_resources(*Visual::MUT & *Out::MUT)
            .map(fade)
            .build()
    }
}

// App holds Visual and Out, and declares the operator.
impl_bean!(
    name = App,
    provides = (Visual::MUT),
    injects = (Out::MUT),
    state = NoState,
    operators = (Fade),
);

impl Setup for App {
    fn setup(self) -> impl Tick<Self> {
        // Fade writes: the second one waits on what the first wrote.
        Self::query().apply(Fade).filter(Visual::MUT).apply(Fade).build()
    }
}
```

- An operator is written as `impl Operator for Fade`, with the base steps
  and its own `.build()`. It is not written for one module: it fits any
  bean with a pipeline that holds every bean of its use list, as a provide
  or as an inject, in any order.
- A bean declares the operators it applies: `operators = (Fade, Paint)` in
  `impl_bean!`, one `Applies<O>` each. The declaration is the fit check. A
  bean under `MUT` is lent to an operator that reads it or writes it; a
  bean under `T` only to one that reads it. A bean that is not held, or a
  write of a bean under `T`, is `PipelineError<4>` at the declaration.
- `.apply(O)` sits under the current filter like a system and takes one of
  the sixteen entries of the block, however many systems the operator has.
  An operator that is not declared is `PipelineError<15>` on the call:
  "`Fade` is not among the operators of `App`".
- The author of an operator can give it a name in a pipeline, with a trait
  for the tip:

  ```rust
  trait DoFade: Sized {
      fn fade(self) -> <Self as ApplyStep<Fade>>::Out
      where
          Self: ApplyStep<Fade>,
      {
          ApplyStep::apply(self, Fade)
      }
  }

  // Generics: `E` event, `C` context.
  impl<E, C> DoFade for Init<E, C> {}
  ```

  `Self::query().fade()` is then `.apply(Fade)`, with the same errors on
  the call.
- The operator is run from its type (`Default`): the value passed to
  `.apply` only names it.
- After `.apply` the use list of the operator is the live claim, as after
  `.inject_resources(use list)`. An operator that writes leaves a live
  `Mut`: the next operator or claim is `FilterError<2>` until a filter
  waits on the write (`.filter(Visual::MUT)`). Operators that only read
  follow each other at once.
- The filters an operator opens are blocks of its own pipeline. After the
  operator the module is under the filter it had before it, in the same
  block, with the same event scope.
- An operator that filters on events names its registry, as a module does:
  `impl EventReg for Fade { type Reg = Events; }`.
- With `ph_derive` the same is written `#[derive(Module)]` with
  `#[config(type = operator)]` and `#[inject(…)]` on the operator,
  `#[operators(Fade)]` on the bean, and `#[alias]` on the trait that names
  it, written in the simplest form: `fn fade(self) -> Fade { Fade }`.
- An operator is tested alone like a module:
  `Fade::init(injects)`, `Fade::emit(event, &mut instance, injects)`.
- A bean with a state or a provide is not an operator: applying it is
  `PipelineError<14>`.
- A change of a bean has one cursor (section 6): a scan inside the operator
  takes the change, and a scan of the same bean in the module after it
  does not see it.
- In a block of `Destroy` (section 7a) `.apply(O)` runs the blocks of
  `Destroy` of the operator's own pipeline, as `.forward` there destroys a
  child. An operator has nothing to make, so `Run::init` does nothing for
  it.
- The operator's systems are inlined into the module's emit (PERF-1, probe
  `emit_into_operator`).

### 9. Full example

```rust
use ph_beans::{
    At, BeanInfo, Bit, EmitBit, EventBuf, EventInfo, EventReg, Get, Ix, Marker, Mut, No, NoState,
    Persist, Primitive, Property, Query, Run, Setup, Slot, SlotOf, Tick,
};

// Beans: zero-sized types. The data of a bean is its state.
#[derive(Default)]
struct Id;
#[derive(Default)]
struct Keys;

// The property the states hold: a named `u8`.
#[derive(Default)]
struct Count(u8);

impl Property for Count {
    type Value = u8;
    type Kind = Primitive;
    type Track = No;

    fn get_value(&self) -> &u8 {
        &self.0
    }

    fn set_value(&mut self, value: u8) {
        self.0 = value;
    }
}

impl BeanInfo for Id {
    type Provides = ();
    type Injects = ();
    type Beans = ();
    type State = Persist<Count>;
}


impl BeanInfo for Keys {
    type Provides = ();
    type Injects = ();
    type Beans = ();
    type State = Persist<Count>;
}


// Events. `Update` takes deferred events, so its state holds the buffer.
#[derive(Default)]
struct Update;
struct Draw;

impl BeanInfo for Update {
    type Provides = ();
    type Injects = ();
    type Beans = ();
    type State = Persist<EventBuf>;
}


impl BeanInfo for Draw {
    type Provides = ();
    type Injects = ();
    type Beans = ();
    type State = NoState;
}


impl EventInfo for Update {
    type Parents = ();
    type Reg = Events;
    type Slot = Bit<0>;
}

impl EventInfo for Draw {
    type Parents = Update;
    type Reg = Events;
    type Slot = Bit<1>;
}

// The registry of emit bits: one slot per event.
struct Events;

impl SlotOf<Events> for Bit<0> {
    type Owner = Update;
}

impl SlotOf<Events> for Bit<1> {
    type Owner = Draw;
}



// The module.
#[derive(Default)]
struct App;

impl BeanInfo for App {
    type Provides = (Get<Id>, Mut<Keys>, Mut<Update>);
    type Injects = ();
    type Beans = (Get<Id>, Mut<Keys>, Mut<Update>); // Provides, then Injects
    type State = Persist<Count>;
}


impl At<Id> for App {
    type Ix = Ix<0>;
}

impl At<Keys> for App {
    type Ix = Ix<1>;
}

impl At<Update> for App {
    type Ix = Ix<2>;
}

impl EventReg for App {
    type Reg = Events;
}

// Systems: plain functions over the view of the live claim.
fn boot(args: (&Count, &mut Count)) -> Count {
    let (id, keys) = args;
    keys.0 = 1;
    Count(id.0 + keys.0)
}

fn on_update(args: (&Count, &mut Count)) {
    let (_, keys) = args;
    keys.0 += 1;
}

fn on_draw(args: (&Count, &mut Count)) {
    let (_, keys) = args;
    keys.0 += 10;
}

impl Setup for App {
    fn setup(self) -> impl Tick<Self> {
        App::query()
            .inject_resources(*Id::T & *Keys::MUT)
            .init_state(boot)
            .filter(Update::ON)
            .map(on_update)
            .filter(Update::ON[Draw::ON])
            .map(on_draw)
            .emit(Update::ON[Draw::ON])
            .build()
    }
}

// A module with an inject. Its caller lends the slot of `Keys`.
#[derive(Default)]
struct Logic;

impl BeanInfo for Logic {
    type Provides = ();
    type Injects = Mut<Keys>;
    type Beans = Mut<Keys>;
    type State = NoState;
}


impl At<Keys> for Logic {
    type Ix = Ix<0>;
}

fn grow(keys: &mut Count) {
    keys.0 += 10;
}

impl Setup for Logic {
    fn setup(self) -> impl Tick<Self> {
        Logic::query()
            .inject_resources(*Keys::MUT)
            .map(grow)
            .build()
    }
}

fn main() {
    let mut app = App::init(()).expect("init succeeds"); // slots of Id, Keys, Update; then `boot` once

    App::emit(Update::ON, &mut app, ()); // on_update runs now
    App::defer(Update::ON[Draw::ON], &mut app); // waits in Update's buffer
    App::emit(Update::ON, &mut app, ()); // on_update, then on_draw

    let mut keys = Slot::new(Keys, Persist::new(Count(0)));
    let mut logic = Logic::init(&mut keys).expect("init succeeds");
    Logic::emit((), &mut logic, &mut keys);
    assert_eq!(keys.state.0, 10);
}
```

### 10. Errors

Every failure is a build error that names a code; the tests match the code.
The table is [`errors.md`](errors.md). Codes in use: `FilterError<1>`, `<2>`,
`<4>`–`<7>`, `PipelineError<1>`–`<12>`, `ClaimError<T, 1>` (bean `T` named
twice in one claim list) and `ClaimError<T, 2>` (shared and exclusive).

## Part 2 — planned: `ph_derive`

**Not implemented.** The crate `ph_derive` does not exist. This part records
the decisions taken for it. The derive emits only meta traits; `Query`,
`Setup`, `Tick` and the pipeline stay hand-written.

### 11. One derive, one attribute

```rust
#[derive(Component)]
#[config(state = Count, events = (Update, Draw))]
#[provide(Id::T, Keys::MUT)]
#[derive(Default)]
struct App;

#[derive(Component)]
#[config(type = event, parents = Update, state = EventBuf)]
struct Draw;

#[config(type = dynamic)]
trait Painter { fn paint(&self); }
```

| `type` | On | Emits |
| --- | --- | --- |
| `module` | zero-sized struct | `BeanInfo`, one `At` per bean; with `events`, the registry |
| `event` | zero-sized struct | `BeanInfo`, `EventInfo`, a hidden slot macro |
| `proxy` | zero-sized struct | `BeanInfo`, `ProxyInfo` |
| `dynamic` | trait | `DynObject` for the trait object |

| Key | Where | Meaning |
| --- | --- | --- |
| `state = T` | any bean | `BeanInfo::State = Persist<T>`, `T` a property; `NoState` without the key. `Virtual<T>` is written as it is: `state = Virtual<T>` |
| `parents = X` / `(X, Y)` | `event` | `EventInfo::Parents` |
| `events = (A, B, …)` | `module` | the module's events; the bit is the position in the list |
| `proxy = X::T` | a bean under a proxy | the link to the proxy |

### 12. Decisions

- `#[provide(Id::T, Keys::MUT)]`: the marker decides what a child may take.
  `Keys::MUT` can be injected as `T` or `MUT`, `Id::T` only as `T`.
- `#[inject(Keys::MUT)]` names the access the module asks of its parent.
- A provide is an instance. The bindings between a parent and the instances
  of its children are generated at the parent.
- A child sees the injects and the events of its parent.
- The bit registry is generated through hidden macros: the event's derive
  emits a macro, and the module's derive calls it with the registry and the
  position.
- A child takes the registry of its parent. `EventReg` stays in `ph_beans`:
  it is what lets `Run::emit` reject an event of another registry. The
  derive of the parent writes `impl EventReg` for the module and for every
  child it provides, so a child declares nothing.
- `dynamic` is set on the trait. The inject is `#[inject(Draw::T as Painter)]`;
  the view is taken from the bean's state (`*Id::T`) when that state
  implements the trait.

Open: the type the parent's derive puts the parent-to-child binding in, and
the format of derive errors.

## 13. The descriptor of a bean as an inject

The descriptor of a bean is an ordinary bean, `Info<M>`. It is declared,
held and claimed with the mechanism of sections 1, 2 and 5; nothing is
added to claims or to the run.

```rust
#[derive(Default)]
struct Logic;

impl BeanInfo for Logic {
    type Provides = (Get<Info<App>>, Get<Info<Logic>>);
    type Injects = ();
    type Beans = (Get<Info<App>>, Get<Info<Logic>>);
    type State = NoState;
}

impl At<Info<App>> for Logic { type Ix = Ix<0>; }
impl At<Info<Logic>> for Logic { type Ix = Ix<1>; }

fn report(args: (&Info<App>, &Info<Logic>)) {
    let (app, own) = args;
    let draws = app.desc().declares::<On<Update, On<Draw, ()>>>();
}

Logic::query()
    .inject_resources(Info::<App>::T & Info::<Logic>::T)
    .map(report)
    .build()
```

- `Info<M>` is the structure itself, with no state: `Info::<M>::T` lends
  `&Info<M>`, the way `Id::T` lends the bean `Id`. In an attribute it is
  written `Info<M>::T`.
- **The descriptor is a constant.** `Info<M>` stores nothing (its size is
  zero). `Info::<M>::DESC` is the constant of `M`'s pipeline, and
  `info.desc()` returns it. `M` needs `Setup` only: its pipeline is not
  built and not run, `setup` is named for the type of its tick.
- It is held under `Get`: made by `init`, never changed. So the claim is
  `T` only; `Info::<M>::MUT` is the existing `PipelineError<4>`.
- A module takes it like any bean: it provides it, or injects it from its
  parent, and names its slot with `At`.
- A module can take its own descriptor: `Logic` holds `Info<Logic>` and a
  system of `Logic` claims it. It is the same bean as for any other `M`.
- The constant is the `ModuleDesc` of the pipeline, the same as
  `Update::DESC`: `systems()` stored by `.map`, `forwards()` stored by
  `.forward`, `children()` made by `Run::init`, the events its filters
  name (`listens_to`) and the events it declares with `.emit`
  (`declares`, `reads_queue`). It is asked at build time:
  `const { assert!(Info::<App>::DESC.systems() == 3) }`.

Open:

- The facts not reported yet: which children a pipeline forwards to, the
  claim of each system, the provides, the injects and their access,
  whether the bean has a state.
- A bean without a pipeline has no `Info` yet.
- With `ph_derive`: the attribute that adds `Info<M>` to a module
  (`#[provide(Info<App>::T)]`), so `At` is not written by hand.

## 14. Not implemented

In `ph_beans`:

1. Limits of `.forward`. A child cannot inject its parent itself, nor a
   bean as a trait. The parent does not check that the child's `EventReg`
   names the same registry.
2. A child names its registry by hand (`impl EventReg`). The derive of its
   parent will write it (section 12).
3. `ph_derive` does not exist, so the `DynObject` impl of a `dynamic` trait
   is written by hand.
4. Proxy: no code.
5. A user state struct with `DeferState` has no test; `State = EventBuf` has.
6. `FilterError<6>` is a `const` assert: `cargo build` reports it,
   `cargo check` does not, and no test asserts it.
7. `Info<M>` reports the steps and the events of a pipeline, not its
   claims, children by name, provides or injects (section 13).
8. A `Virtual<T>` state is read with `Run::value` and, when `T` is a
   `Filter`, by a filter. A system cannot claim it (`*Alive::T`): the build
   fails, with no code yet.
9. Properties are written by hand: `#[derive(Property)]` waits for
   `ph_derive`.
10. A state holds one property.
11. An instance dropped without `Run::destroy` is not destroyed, and the
    compiler does not see it.
12. Nothing checks that a child is named in a block of `Destroy`: a
    resource that is not named there is not destroyed, and one named
    twice is destroyed twice.

`ph_derive`: everything in Part 2.
