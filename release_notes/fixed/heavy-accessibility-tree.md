gpui: Send a heavy accessibility tree once the window is quiet. Scrolling a very
long text while assistive technology reads the window no longer rebuilds and
sends the whole tree for every frame.
