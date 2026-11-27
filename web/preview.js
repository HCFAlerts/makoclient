for (const button of document.querySelectorAll(".pause")) {
  const image = button.parentElement.querySelector("img");
  const moving = image.getAttribute("src");
  button.addEventListener("click", () => {
    const stopped = button.getAttribute("aria-pressed") !== "true";
    button.setAttribute("aria-pressed", String(stopped));
    button.textContent = stopped ? "Play animation" : "Stop animation";
    image.src = stopped ? moving.replace(".gif", ".webp") : moving;
  });
}
