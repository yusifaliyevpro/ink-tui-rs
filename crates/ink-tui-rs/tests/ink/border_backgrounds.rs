use crate::support::*;

#[test]
fn vertical_border_background_does_not_bleed_into_content_rows() {
    let output = render_debug(
        100,
        jsx! {
            <Box borderStyle="classic" borderBackgroundColor="cyan" alignSelf="flex-start" width={12}>
                <Text>"Text longer than the Box width, so will definitely wrap."</Text>
            </Box>
        },
    );
    let rows: Vec<&str> = output.lines().collect();
    let side = "\x1b[46m|\x1b[49m";
    for row in &rows[1..rows.len() - 1] {
        assert!(row.starts_with(side) && row.ends_with(side), "{row:?}");
        assert_eq!(row.matches("\x1b[46m").count(), 2);
    }
}
