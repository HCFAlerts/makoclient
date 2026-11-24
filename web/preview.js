for (const button of document.querySelectorAll(".pause")) {
  const image = button.parentElement.querySelector("img");
  const moving = image.getAttribute("src");
  button.addEventListener("click", () => {
    const paused = button.getAttribute("aria-pressed") !== "true";
    button.setAttribute("aria-pressed", String(paused));
    button.textContent = paused ? "Play animation" : "Pause animation";
    image.src = paused ? moving.replace(".gif", ".webp") : moving;
  });
}
