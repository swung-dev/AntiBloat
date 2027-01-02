// The one way hBrowser asks, in its own pages and in its window, in the same form as the rest of the suite: the title is the question, below it stands what is lost, and then the verb and Cancel.
const H = "http://www.w3.org/1999/xhtml";
/** Something is lost, so Esc and Enter both cancel. Gives whether the answer was the verb. */
export const sure = (D, title, text, verb) => new Promise(done => {
  const make = (t, s = "", c = "") => { const e = D.createElementNS(H, t); e.textContent = s; e.className = c; return e; };
  const d = make("dialog", "", "b-ask"), h = make("h2", title), p = make("p", text), row = make("div"), yes = make("button", verb, "bad"), no = make("button", "Cancel");
  h.id = "b-ask-title"; p.id = "b-ask-text";
  d.setAttribute("aria-labelledby", h.id); d.setAttribute("aria-describedby", p.id);
  let said = false;
  yes.addEventListener("click", () => { said = true; d.close(); });
  no.addEventListener("click", () => d.close());
  d.addEventListener("close", () => { d.remove(); done(said); }, { once: true });
  row.append(yes, no); d.append(h, p, row);
  (D.body ?? D.documentElement).append(d);
  d.showModal();
  no.focus();
});
