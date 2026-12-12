function initPostFilters() {
  const search = document.querySelector("#post-search")
  const tags = Array.from(document.querySelectorAll("[data-tag-filter]"))
  const cards = Array.from(document.querySelectorAll("[data-post-card]"))
  const empty = document.querySelector("#posts-empty")
  const count = document.querySelector("#posts-count")
  const clear = document.querySelector("#clear-filters")
  if (!cards.length && !search) return

  let active = tags.find((b) => b.getAttribute("aria-pressed") === "true")?.dataset.tagFilter || ""

  function apply() {
    const q = (search?.value || "").trim().toLowerCase()
    let visible = 0
    for (const card of cards) {
      const cardTags = (card.dataset.tags || "").split(",").filter(Boolean)
      const show = (!active || cardTags.includes(active)) && (!q || (card.dataset.search || "").includes(q))
      card.hidden = !show
      if (show) visible += 1
    }
    for (const btn of tags) {
      const on = (btn.dataset.tagFilter || "") === active
      btn.setAttribute("aria-pressed", on ? "true" : "false")
      btn.dataset.variant = on ? "default" : "outline"
    }
    if (empty) empty.hidden = visible > 0
    if (count) {
      const noun = visible === 1 ? "post" : "posts"
      count.textContent = active || q ? `${visible} matching ${noun}` : `${visible} ${noun}`
    }
  }

  for (const btn of tags) {
    btn.addEventListener("click", (e) => {
      e.preventDefault()
      active = btn.dataset.tagFilter || ""
      const url = new URL(window.location.href)
      if (active) url.searchParams.set("tag", active)
      else url.searchParams.delete("tag")
      window.history.replaceState(null, "", url.pathname + url.search)
      apply()
    })
  }
  search?.addEventListener("input", apply)
  clear?.addEventListener("click", () => {
    active = ""
    if (search) search.value = ""
    window.history.replaceState(null, "", "/")
    apply()
  })
}

function initCopyLink() {
  const btn = document.querySelector("#copy-link")
  const label = btn?.querySelector(".copy-link-label")
  if (!btn || !label) return
  let timer = 0
  btn.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(window.location.href)
      label.textContent = "Copied"
    } catch {
      label.textContent = "Copy failed"
    }
    clearTimeout(timer)
    timer = window.setTimeout(() => {
      label.textContent = "Copy link"
    }, 1500)
  })
}

function initToc() {
  const links = Array.from(document.querySelectorAll(".toc-link"))
  if (!links.length) return
  const mobile = document.querySelector(".toc-mobile")
  if (mobile) {
    for (const link of mobile.querySelectorAll(".toc-link")) {
      link.addEventListener("click", () => {
        mobile.open = false
      })
    }
  }
  const headings = Array.from(document.querySelectorAll(".prose h2[id], .prose h3[id]"))
  if (!headings.length || !("IntersectionObserver" in window)) return
  const observer = new IntersectionObserver(
    (entries) => {
      const hit = entries.find((e) => e.isIntersecting)
      if (!hit) return
      for (const link of links) {
        if (link.getAttribute("href") === `#${hit.target.id}`) link.setAttribute("aria-current", "location")
        else link.removeAttribute("aria-current")
      }
    },
    { rootMargin: "-80px 0px -70% 0px", threshold: 0 },
  )
  for (const h of headings) observer.observe(h)
}

initPostFilters()
initCopyLink()
initToc()
