# ph_derive

Derives for [`ph_beans`](../ph_beans/README.md). Each derive reads the attributes of a struct and expands to one macro of `ph_beans`; the macro holds the rules. The attribute `#[alias]` gives an operator its name in a pipeline.

| Derive | Expands to | Attributes |
| --- | --- | --- |
| `Module` | `ph_beans::impl_bean!` | `#[config(type = operator, state = …)]`, `#[provide(…)]`, `#[inject(…)]`, `#[operators(…)]` |
| `Property` | `ph_beans::impl_property!` | `#[primitive(tracked = …)]` |

```rust
use ph_beans::Persist;
use ph_derive::{Module, Property};

#[derive(Default, Property)]
struct Count(u8);

#[derive(Default, Module)]
#[config(state = Persist<Count>)]
struct Id;

#[derive(Default, Module)]
#[config(state = Persist<Count>)]
struct Keys;

#[derive(Default, Module)]
#[provide(Id::T, Keys::MUT)]
struct App;
```

## Module

- `#[provide(Id::T, Keys::MUT)]` lists the beans the bean provides, by their markers.
- `#[inject(Tally::MUT)]` lists the beans it takes from its parent: none, one or two.
- Whether the bean has a pipeline is its own `Setup` impl, not an attribute.
- `#[config(state = Persist<Count>)]` names its state. Without it the bean owns none (`NoState`).
- `#[config(type = operator)]` says the bean is an operator: it has a pipeline of its own (it implements `Operator`), and other beans apply it. Its `#[inject(…)]` is its use list, the beans of its host it reads and writes. An operator has no slot in its host, so `state` and `#[provide(…)]` beside it are refused.
- `#[operators(Fade, Paint)]` lists the operators the bean applies. A bean that cannot lend an operator the beans it uses is refused here.

The bean list is the provides, then the injects. Each bean gets its slot in that order, so no index is written by hand. Today a module holds at most four beans, and at most three when it injects one; the limit is to grow to sixteen.

An inject lent as a trait (`Dyn`) is not supported: declare that bean by hand.

## Operators and `#[alias]`

```rust
use ph_beans::{Marker, Operator, Persist, Query, Setup, Tick};
use ph_derive::{Module, Property, alias};

#[derive(Default, Property)]
struct Num(u32);

#[derive(Default, Module)]
#[config(state = Persist<Num>)]
struct Out;

fn count(out: &mut Num) {
    out.0 += 1;
}

/// Counts in the `Out` of the bean that applies it.
#[derive(Default, Module)]
#[config(type = operator)]
#[inject(Out::MUT)]
struct Tally;

impl Operator for Tally {
    fn setup(self) -> impl Tick<Self> {
        Self::query().inject_resources(*Out::MUT).map(count).build()
    }
}

/// The name of `Tally` in a pipeline.
#[alias]
trait DoTally {
    fn tally(self) -> Tally {
        Tally
    }
}

#[derive(Default, Module)]
#[provide(Out::MUT)]
#[operators(Tally)]
struct App;

impl Setup for App {
    fn setup(self) -> impl Tick<Self> {
        Self::query().tally().build()
    }
}
```

`#[alias]` stands on a trait written in the simplest form: each method takes `self` and its arguments, and returns the operator it stands for. It turns the trait into the one a pipeline calls: `.tally()` is `.apply(Tally)`, with the same errors on the call. A trait may hold several methods, and only methods.

An argument reaches the operator through its type: `fn paint_on<F: 'static>(self, _filter: F) -> PaintOn<F>`. The operator is run from its type alone, so a value an argument carries is not kept.

## Property

The struct is a newtype: a tuple struct with one field, the value.

- `#[primitive(tracked = false)]`: plain data. This is the default.
- `tracked = true` counts the writes of the property, so a filter can scan them.

## Resource

There is no derive for a resource: it is a bean. `#[config(state = Persist<Handle>)]` declares one, and its pipeline releases the handle with `.release_state`.

## Events

There is no derive for an event. `EventInfo` is written by hand.

## License

Licensed under the [GNU GPL v3 or later](../../LICENSE) (`GPL-3.0-or-later`).
