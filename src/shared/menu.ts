// Native <details> keeps focus inside the menu while tabbing between its actions.
export function dismissMenu(event: FocusEvent | KeyboardEvent) {
  const menu = event.currentTarget as HTMLDetailsElement
  if (event instanceof FocusEvent && event.relatedTarget instanceof Node && menu.contains(event.relatedTarget)) return
  menu.open = false
  if (event instanceof KeyboardEvent) menu.querySelector('summary')!.focus()
}
