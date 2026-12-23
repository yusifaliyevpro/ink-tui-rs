use ink_tui::prelude::*;

struct User;

fn main() {
    let _ = jsx! { <Box padding={"1".to_string()} /> };
    let _ = jsx! { <Text bold={1}>"x"</Text> };
    let user = User;
    let _ = jsx! { <Text>{user}</Text> };
}
