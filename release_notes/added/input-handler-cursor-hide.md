gpui: `InputHandler::hides_cursor_on_text_input` and
`EntityInputHandler::hides_cursor_on_text_input` (default `true`) let a
non-editable IME input handler, such as a file list with type-ahead, keep the
mouse pointer visible when `CursorHideMode::OnTextInput` is active.
