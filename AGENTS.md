# AGENTS.md

## Tests
* Prefer adding new tests to `bindgen-tests/` rather than `fixtures/`.
* Before adding a test, name a bug it would catch that the existing tests don't.
* Avoid testing code generation with string matching.  Test the behavior of the generated code
  instead. If there's no separate behavior to test, don't add a test.

## Comments
* Write comments for someone reading the code later who hasn't seen the PR. Explain what isn't clear
  from the code, like an invariant or an FFI requirement.
* Don't describe the change itself: what the code did before, why it changed, or which bug it fixes.
  Put that in the commit message or PR description.

## PR instructions
* Squash all changes into a small number of commits -- usually 1.
