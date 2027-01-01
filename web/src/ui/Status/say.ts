/** Long enough to be heard. Then only the line on the page has the words. */
const KEPT_MS = 7_000;

/**
 * Has a screen reader say `words` once it is done with what it is saying, also
 * while something open hides the page. The function it gives takes them back.
 */
export function say(words: string): () => void {
  const line = document.createElement("p");
  line.textContent = words;
  // In `index.html`, so that it is there before the first words.
  document.getElementById("announcer")?.append(line);
  const takeBack = () => {
    line.remove();
  };
  setTimeout(takeBack, KEPT_MS);
  return takeBack;
}
