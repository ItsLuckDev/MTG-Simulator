for (const button of document.querySelectorAll("[data-life]")) {
    button.addEventListener("click", () => {
        const counter = document.getElementById(button.dataset.life);
        counter.textContent = Number(counter.textContent) + Number(button.dataset.delta);
    });

    
}
