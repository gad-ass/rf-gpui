gpui: `Window::scroll_room_at` tells in which directions what is under a
point can be scrolled. An element that scrolls in a listener of its own
answers with `Window::tell_scroll_room`.
