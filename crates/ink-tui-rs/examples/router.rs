//! Port of Ink's `examples/router`. It uses React Router, and a context is all it takes here.

use ink_tui::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Route {
    Home,
    About,
}

static NAVIGATE: Context<Option<SetState<Route>>> = create_context(|| None);

fn use_navigate() -> SetState<Route> {
    use_context(&NAVIGATE).expect("`use_navigate` only works inside of `App`")
}

#[component]
fn Home() -> Element {
    let app = use_app();
    let navigate = use_navigate();

    use_input(move |input, key| {
        if input == "q" {
            app.exit();
        }

        if key.return_ {
            navigate.set(Route::About);
        }
    });

    jsx! {
        <Box flexDirection="column">
            <Text bold color="green">"Home"</Text>
            <Text>"Press Enter to go to About, or \"q\" to quit."</Text>
        </Box>
    }
}

#[component]
fn About() -> Element {
    let app = use_app();
    let navigate = use_navigate();

    use_input(move |input, key| {
        if input == "q" {
            app.exit();
        }

        if key.return_ {
            navigate.set(Route::Home);
        }
    });

    jsx! {
        <Box flexDirection="column">
            <Text bold color="blue">"About"</Text>
            <Text>"Press Enter to go back Home, or \"q\" to quit."</Text>
        </Box>
    }
}

#[component]
pub fn Routes() -> Element {
    let (route, navigate) = use_state(|| Route::Home);
    jsx! {
        <NAVIGATE value={Some(navigate)}>
            match route {
                Route::Home => <Home />,
                Route::About => <About />,
            }
        </NAVIGATE>
    }
}

fn main() -> Result {
    render(jsx! { <Routes /> }).wait_until_exit()
}
