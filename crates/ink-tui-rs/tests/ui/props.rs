use ink_tui::prelude::*;

fn main() {
    let _ = jsx! { <Box flexDirection="colum" /> };
    let _ = jsx! { <Box flex_direction="column" /> };
    let _ = jsx! { <Box paddin={1} /> };
    let _ = jsx! { <Box onClick={1} /> };
    let _ = jsx! { <Box padding="1" /> };
    let _ = jsx! { <Box padding=1 /> };
    let _ = jsx! { <Box width="wide" /> };
    let _ = jsx! { <Box padding={1} padding={2} /> };
    let _ = jsx! { <Text bold="true">"x"</Text> };
    let _ = jsx! { <Text color="gren">"x"</Text> };
    let _ = jsx! { <Text color="#12345">"x"</Text> };
    let _ = jsx! { <Text color={if true { "blue" } else { "bleu" }}>"x"</Text> };
    let _ = jsx! { <Text color>"x"</Text> };
    let _ = jsx! { <Box borderStyle="rounded" /> };
    let _ = jsx! { <Box borderStyle={{ topLeft: "+", tpo: "-" }} /> };
    let _ = jsx! { <Box borderStyle={{ topLeft: "+" }} /> };
    let _ = jsx! { <Box aria-role="buton" /> };
    let _ = jsx! { <Box aria-state={{ cheked: true }} /> };
    let _ = jsx! { <Text {...props}>"x"</Text> };
}
