/** Shows a row someone searched for: scrolls to it, focuses it and lights it up
 * for a moment. */
export const lightUp = (row: HTMLElement) => {
  row.scrollIntoView({ block: "center" });
  row.tabIndex = -1;
  row.focus({ preventScroll: true });
  row.classList.remove("found-setting");
  void row.offsetWidth; // Starts the light again for a second search.
  row.classList.add("found-setting");
};
