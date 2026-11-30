# ph_data

A data pipeline records resource claims (`.inject_resources`), init, maps/filters/emit, and `.build()`. [`Descriptor`](src/lib.rs) carries a single status for that chain. [`Setup::setup`](src/container/operators/build/built.rs) returns a tick only when the status is ready. Design: [`docs/sdd/design.md`](docs/sdd/design.md). Error codes: [`docs/errors.md`](docs/errors.md). Performance requirements: [`docs/performance.md`](docs/performance.md).

```rust
use ph_data::{
    At, DataInfo, Get, Ix, Marker, Mut, No, Persist, Primitive, Property, Query, Run, Setup, Tick,
};

#[derive(Default)]
struct Id;
#[derive(Default)]
struct Keys;
#[derive(Default)]
struct App;

// A state holds a property: a named value, not a raw `u8`.
#[derive(Default)]
struct Count(u8);

impl Property for Count {
    type Value = u8;
    type Kind = Primitive; // plain data
    type Track = No; // `Yes` counts writes, so a filter can scan them

    fn get_value(&self) -> &u8 {
        &self.0
    }

    fn set_value(&mut self, value: u8) {
        self.0 = value;
    }
}

impl DataInfo for Id {
    type Provides = ();
    type Injects = ();
    type Entries = ();
    type State = Persist<Count>;
}


impl DataInfo for Keys {
    type Provides = ();
    type Injects = ();
    type Entries = ();
    type State = Persist<Count>;
}


impl DataInfo for App {
    type Provides = (Get<Id>, Mut<Keys>);
    type Injects = ();
    type Entries = (Get<Id>, Mut<Keys>);
    type State = Persist<Count>;
}


impl At<Id> for App {
    type Ix = Ix<0>;
}

impl At<Keys> for App {
    type Ix = Ix<1>;
}

// `*Id::T` lends the property of `Id`; `Id::T` would lend the data itself.
fn boot(args: (&Count, &mut Count)) -> Count {
    let (id, keys) = args;
    Count(id.0.wrapping_add(keys.0))
}

impl Setup for App {
    fn setup(self) -> impl Tick<Self> {
        App::query()
            .inject_resources(*Id::T & *Keys::MUT)
            .init_state(boot)
            .build()
    }
}

fn main() {
    let mut instance = App::init(()).expect("init succeeds"); // slots of Id and Keys, then boot once
    App::emit((), &mut instance, ()); // the caller lends injects; App has none
}
```

## License

Licensed under the [GNU GPL v3 or later](../../LICENSE) (`GPL-3.0-or-later`).
