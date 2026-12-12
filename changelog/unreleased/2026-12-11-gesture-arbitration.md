- **Nested gestures.** Touch presses, axis-constrained drags, scroll views and active text
  selection now compete per pointer; a second finger cancels the single-finger gesture before a
  pinch, and removing a candidate cancels its pending gesture. Competing mouse drags use the same
  arena, and Windows pen contacts use a smaller movement threshold than fingers.
