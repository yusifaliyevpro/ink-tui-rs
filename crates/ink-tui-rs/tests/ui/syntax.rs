use ink_tui::prelude::*;

fn main() {
    let is_open = true;
    let items = vec![1, 2];
    let _ = jsx! { <Text>Hello world, {1}</Text> };
    let _ = jsx! { <Text>"a"</Box> };
    let _ = jsx! { <Text>"a" };
    let _ = jsx! { <Text>"a"</Text> <Text>"b"</Text> };
    let _ = jsx! { <Box>{is_open && <Text>"a"</Text>}</Box> };
    let _ = jsx! { <Box>{is_open ? <Text>"a"</Text> : <Text>"b"</Text>}</Box> };
    let _ = jsx! { <Box>{items.iter().map(|item| <Text>{item}</Text>)}</Box> };
    let _ = jsx! { <div>"a"</div> };
    let _ = jsx! { <Spacer>"a"</Spacer> };
    let _ = jsx! { <Static items={items}><Text>"a"</Text></Static> };
    let _ = jsx! { <Suspense fallback="Loading"><Text>"a"</Text></Suspense> };
}
