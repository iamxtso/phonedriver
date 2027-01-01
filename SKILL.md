---
name: pd
description: "Operate an Android or iOS app through the pd CLI. Inspect the UI, take screenshots, interact with the device, and evaluate an XML journey of GUI steps."
---

# pd specialist

## Interacting with devices

Use the `pd snapshot` command to inspect the UI of an app as compact text with `@eN` refs. Use the `pd screen` command to visually inspect the UI and obtain bounding coordinates for visual regions. `pd snapshot` prints the UI as text. `pd screen capture -o <file path>` saves a PNG.

The commands choose the device when one device is connected. When more than one device is connected, pass `--device=<id>`. Run `pd devices` to list the ids.

Ask before you use a physical device. Do not take a device that another session holds.

### UI dump
`pd snapshot` returns the UI elements on screen as compact text:

```text
app com.android.settings
@e7 switch "Dark theme" off
@e8 button "b0"
```

Each line is `@ref role "label" value`. The `@eN` ref is the target that `tap`, `type --into` and the other action verbs accept. It belongs to the screen this read returned.

Use `snapshot` to examine an app. By default it returns only elements that have content or that you can work. To return all elements, run `pd --json snapshot --full`. A node then shows `hidden`, `off_screen` or `disabled` when it is true.

Use these flags to narrow a read:

- `--interactive` shows the controls that take input.
- `--within @e12` shows one element's subtree.
- `--max-lines N` stops after N lines.
- `--diff` shows what changed.
- `pd find 'Dark theme'` shows the lines that hold that text.

If a `snapshot` is not enough, use `pd screen capture --annotate` to inspect the app.

### Screenshot
`pd screen capture -o <file path>` saves a PNG of the current device screen to `<file path>`. `--output=<file path>` names the same file.

Use `screen capture` as a secondary means of examining an Android app
Examples:
- Understanding the content of an on-screen image
- Looking at a `WebView` (web content does not always appear in the ui dump)
- Trying to find a UI element by its visual appearance

**IMPORTANT**: Always *VISUALLY* examine the PNG image returned from any `pd screen` command BEFORE doing anything else.

#### Annotated screenshot
`pd screen capture --annotate -o <file path>` (or `-a -o <file path>`)
`pd screen resolve --screenshot <path> --string <string>` changes a label into a coordinate.

The `--annotate` command draws a number and a box around each UI element. Use this command to find an element that the `snapshot` output does not list.

To refer to these labels in input commands, use `screen resolve` to convert labels into coordinates:

`pd screen resolve --screenshot <file path> --string "#3"` returns `<x coord of region 3> <y coord of region 3>`

To save turns, you can combine shell commands:

`adb shell input $(pd screen resolve --screenshot screen.png --string "tap #34")`

This command taps on region #34 from `screen.png`

### Input
Use the `pd` action commands to work the device. Look at the `role` of an element in `pd snapshot` to see what you can do with it.

- **Tap:** Run `pd tap @e4` for `@e4 button "Continue"`. Run `pd tap 152,23` or `pd tap 152 23` for a point. Run `pd tap 'Search'` for text that only one element holds. When a row and its control share a label, add `--role switch`, as in `pd tap 'Dark theme' --role switch`. Run `pd tap '#toggle'` for a resource id. Quote the `#` so the shell passes it. Add `--long 800` to hold the press or `--count 2` to tap twice.
- **Scroll:** Run `pd scroll down` to scroll the largest scrollable element and show more of it. Run `pd scroll down --until 'Row 24'` to scroll until that text is on screen. When several panes scroll, name one with `pd scroll down --within @e7`. `--collect` prints every row the list passed, and `--max N` caps the scrolls.
- **Swipe:** `pd swipe up --from 250,400 --distance 0.25` moves the finger up one quarter of the screen height. Do not add `--fast` when you want a slow scroll; the flag makes a list move on by itself. Use `swipe` when the gesture is the point, as when you dismiss a card.
- **Drag and pinch:** `pd drag 200,400 200,800` drags from one point to another. `pd pinch out --at @e12` zooms in with two fingers; `in` zooms out.
- **Press:** Run `pd press enter`, `pd press back`, `pd press home`, or `pd press hide-keyboard`.

#### Text Input
Use `pd type` to enter text. Pass the text as one argument; spaces and special characters need no `%s` or escaping.

- **Type:** `pd type 'Tea & coffee' --into @e32` taps the field first and replaces its text. Add `--append` to add after the field's text, `--submit` to press Enter after the text, or `--mode keys` to type one key at a time. Without `--into`, check which field has focus first.
- **Clear:** `pd clear @e32` empties a field.
- **Secrets:** `pd type --secret --into @e34` reads the value from standard input or `PHONEDRIVER_SECRET`. Keep the value out of arguments, logs, reports, and screenshots.

### Android Interaction Rules
1. Always ensure text input fields show `FOCUSED` in their state before entering text, or use `pd type --into` to focus the field first.
2. If an element shows a `scrollable` action, try scrolling it with `pd scroll` when looking for missing UI elements.
3. Always scroll slowly with `pd scroll`; add `--fast` only when you want a list to move on by itself.
4. Content may take time to load; if a `pd snapshot` is missing information after you take an action, wait a few seconds, then run `pd snapshot` again to see if anything changes.

## Running journey tests

A journey test works the device. Use `pd snapshot` and `pd screen` to evaluate a journey. The instructions above apply here as well.

A journey is a test of an app written in XML. It holds a list of `<action>` elements. For example:
```xml
<journey name="My Journey">
   <description>
      A sample journey to illustrate the format
   </description>
   <actions>
     <action>
       Tap the "Home" icon
     </action>
     <action>
       Verify that the app is on its Home screen
     </action>
   </actions>
</journey>
```

Evaluate the `<actions>` in order. Evaluate each `<action>` on its own.
The journey passes when every `<action>` passes.

A journey is a test case for an app. The journey XML is the source of truth. If the app disagrees with the journey, the app has failed. If the app exits, crashes or freezes, stop the evaluation and mark the journey as failed.

**IMPORTANT** - Do each step exactly as it is written. Do each step on its own, without the other steps. If an action says to `"tap the first search result"`, find the search results and tap the first one. Do this even if you know what the person meant, and even if another result is better.

### Taking actions
Some `<action>` elements specify an interaction with the app. Do the interaction. Then check that the app did not crash and did not do something you did not expect. This is the only check that an `<action>` gets.

If you cannot do the interaction as it is written, the journey fails.
Example:
```<action>Click the red button</action>```
If you find no red button on the screen, the journey fails.

If an `<action>` names several actions, do each action on its own and evaluate each one on its own:
Example:
```<action>Search for soda and add the first result to the cart</action>```
Evaluate this action as two actions:
```
<action>Search for soda</action>
<action>Add the first result to the cart</action>
```

If an `<action>` does not describe an interaction, tell the user that the journey is malformed. Stop the evaluation. Name the error.

### Verifying expectations
An `<action>` that begins with "check" or "verify" states what you expect the app to show now. Read the current screen and check each expectation.

Read the current screen without touching the app. Do not scroll, do not close a dialog and do not move to another screen.
Example:
```<action>Check if "Switch 2" is visible on the screen</action>```
This action needs the current screen only. If "Switch 2" is not on the screen, the action fails.

If an expectation is not met, mark the `<action>` as failed and end the evaluation. One `<action>` can hold several expectations.
Example:
```<action>Verify that the app is on the Home screen, the Home icon is blue, and the temperature is displayed</action>```
This `<action>` fails when ANY of these is not true:
- The app is on the Home screen.
- There is a Home icon and it is blue.
- The screen shows a temperature.

### Handling failure
Evaluate the journey as a test. A failure is an expected result. Report the failure well.

Do not debug or try to make the journey pass. Assume that the tools show you the correct output. Your task is to find out if the app can do the steps in the journey. Put your suggestions for a fix, a question or an improvement in the report at the end.

### Summarizing
Write a Markdown report after you evaluate the journey. Write the report even when the journey stops early.

Use this format:

```markdown
# Journey: <Name of the journey>

## Results

  <!-- Append "✅" to the action header if the instruction was evaluated or "❌" if the instruction could not be evaluated -->
### Action: Click the blue button ✅
- **Commands**:
  <!-- A list of the commands executed while evaluating the instruction -->
  - `pd swipe down --from 490,200 --distance 0.25`
  - `pd tap 45,920`
- **Screenshot**: [switch_2_screenshot.png](path/to/screenshot)
  <!-- Failure reasons, feedback, or other useful information -->
- **Comment**: The journey step doesn't specify that the button requires scrolling to see

### Action: Check if "Switch 2" is visible on the screen ✅
- **Screenshot**: [switch_2_screenshot.png](path/to/screenshot)
- **Comment**: Confirmed both in the snapshot and visually

### Action: The home screen is shown ❌
- **Screenshot**: [home_screen_screenshot.png](path/to/screenshot)
- **Comment**: The settings page was shown

<!-- Append nothing to the action header if the action was not evaluated because the journey execution ended early -->
### Action: Swipe down to view active notifications
```
