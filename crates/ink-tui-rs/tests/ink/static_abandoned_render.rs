use crate::support::*;

#[component]
fn MaybeSuspends(data: Option<Resource<()>>) -> Result<Element> {
    if let Some(data) = data {
        data.read()?;
    }
    Ok(jsx! { <Text>"Live"</Text> })
}

#[test]
fn abandoned_transition_render_does_not_replace_committed_static() {
    let example = |key: &str, data: Option<Resource<()>>, items: Vec<&'static str>| {
        jsx! {
            <Suspense fallback={<Text>"Loading"</Text>}>
                <Static key={key} items={items}>{|item, _| jsx! { <Text key={item}>{item}</Text> }}</Static>
                <MaybeSuspends data={data} />
            </Suspense>
        }
    };
    let app = start_concurrent(example("committed", None, vec!["first"]));
    assert_eq!(app.last_frame(), "first\nLive");
    start_transition(|| app.rerender(example("abandoned", Some(Resource::pending()), vec!["abandoned"])));
    settle();
    app.rerender(example("committed", None, vec!["first", "second"]));
    assert_eq!(app.last_frame(), "first\nsecond\nLive");
}
