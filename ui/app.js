import { toast } from "/vendor/clanker-ui/clanker-ui-overlays.min.js"

function initPostFilters() {
  const searchInput = document.querySelector("#post-search")
  const tagButtons = Array.from(document.querySelectorAll("[data-tag-filter]"))
  const cards = Array.from(document.querySelectorAll("[data-post-card]"))
  const emptyState = document.querySelector("#posts-empty")
  const countEl = document.querySelector("#posts-count")
  const clearBtn = document.querySelector("#clear-filters")

  if (!cards.length && !searchInput) return

  let activeTag =
    tagButtons.find((btn) => btn.getAttribute("aria-pressed") === "true")?.dataset.tagFilter || ""

  function apply() {
    const query = (searchInput?.value || "").trim().toLowerCase()
    let visible = 0

    for (const card of cards) {
      const tags = (card.dataset.tags || "").split(",").filter(Boolean)
      const haystack = card.dataset.search || ""
      const tagOk = !activeTag || tags.includes(activeTag)
      const queryOk = !query || haystack.includes(query)
      const show = tagOk && queryOk
      card.hidden = !show
      if (show) visible += 1
    }

    for (const btn of tagButtons) {
      const selected = (btn.dataset.tagFilter || "") === activeTag
      btn.setAttribute("aria-pressed", selected ? "true" : "false")
      btn.dataset.variant = selected ? "default" : "outline"
    }

    if (emptyState) emptyState.hidden = visible > 0
    if (countEl) {
      const noun = visible === 1 ? "post" : "posts"
      countEl.textContent = activeTag || query
        ? `${visible} matching ${noun}`
        : `${visible} ${noun}`
    }
  }

  for (const btn of tagButtons) {
    btn.addEventListener("click", (event) => {
      event.preventDefault()
      activeTag = btn.dataset.tagFilter || ""
      const url = new URL(window.location.href)
      if (activeTag) {
        url.searchParams.set("tag", activeTag)
      } else {
        url.searchParams.delete("tag")
      }
      window.history.replaceState(null, "", url.pathname + url.search)
      apply()
    })
  }

  if (searchInput) {
    searchInput.addEventListener("input", apply)
  }

  if (clearBtn) {
    clearBtn.addEventListener("click", () => {
      activeTag = ""
      if (searchInput) searchInput.value = ""
      window.history.replaceState(null, "", "/")
      apply()
    })
  }
}

function initCopyLink() {
  const btn = document.querySelector("#copy-link")
  if (!btn) return

  btn.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(window.location.href)
      toast.success("Link copied", { description: "Post URL copied to clipboard." })
    } catch {
      toast.error("Copy failed", { description: "Copy the URL from the address bar." })
    }
  })
}

function initToc() {
  const tocLinks = Array.from(document.querySelectorAll(".toc-link"))
  if (!tocLinks.length) return

  const mobileToc = document.querySelector(".toc-mobile")
  if (mobileToc) {
    for (const link of mobileToc.querySelectorAll(".toc-link")) {
      link.addEventListener("click", () => {
        mobileToc.open = false
      })
    }
  }

  const headings = Array.from(document.querySelectorAll(".prose h2[id], .prose h3[id]"))
  if (!headings.length || !("IntersectionObserver" in window)) return

  function setActive(id) {
    for (const link of tocLinks) {
      if (link.getAttribute("href") === `#${id}`) {
        link.setAttribute("aria-current", "location")
      } else {
        link.removeAttribute("aria-current")
      }
    }
  }

  const observer = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        if (entry.isIntersecting) {
          setActive(entry.target.id)
          break
        }
      }
    },
    { rootMargin: "-80px 0px -70% 0px", threshold: 0 },
  )

  for (const heading of headings) {
    observer.observe(heading)
  }
}

initPostFilters()
initCopyLink()
initToc()
