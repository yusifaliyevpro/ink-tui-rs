use crate::support::*;
use crate::suspend_terminal::Example;

fn does_not_write_while_suspended(columns: usize) {
    let slot = Slot::new();
    let instance = start_with(jsx! { <Example app={slot} /> }, RenderOptions::default());
    let suspension = slot.get().suspend().unwrap();
    instance.stdout.clear();
    instance.stdout.resize(columns, 24);
    assert_eq!(instance.stdout.output(), "");
    suspension.resume();
    assert!(instance.stdout.output().contains("hello"));
}

cases! { does_not_write_while_suspended:
    fn resize_to_80_columns_does_not_write_while_suspended(80);
    fn resize_to_120_columns_does_not_write_while_suspended(120);
}
