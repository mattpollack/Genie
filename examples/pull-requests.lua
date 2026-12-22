-- Your open pull requests on GitHub, in a view and in search. Needs the `gh` command, signed in.
local function refresh(state)
  genie.run({
    "gh", "search", "prs", "--author=@me", "--state=open", "--limit=50",
    "--json=number,title,url,repository",
  }, function(state, r)
    if not r.ok then
      state.error = r.stderr ~= "" and r.stderr or "gh failed"
      return
    end
    local prs = {}
    for i, pr in genie.json(r.stdout) do
      prs[i] = {
        id = pr.url, kind = "pr", value = pr.url, url = pr.url, title = pr.title, icon = "⇄",
        subtitle = pr.repository.nameWithOwner .. " #" .. string.format("%d", pr.number),
      }
    end
    state.prs, state.error, state.loaded = prs, "", true
  end, { latest = "prs" })
end

return {
  title = "Pull requests",
  state = { prs = {}, error = "", loaded = false, query = "" },
  on_open = refresh,
  watch = { every = 300, run = refresh },
  source = { items = function(state) return state.prs end },
  keys = { { key = "cmd-r", title = "Refresh", run = refresh } },
  input = {
    label = "Filter", icon = "⇄", color = "green",
    placeholder = "Filter pull requests…", submit_label = "Open",
    on_change = function(state, text) state.query = string.lower(text) end,
    on_submit = function(_, _, _, item)
      if not item then return false end
      genie.act(item)
      return true
    end,
  },
  view = function(state)
    if state.error ~= "" then return ui.text { state.error, color = "red" } end
    if not state.loaded then return ui.text { "Loading…", color = "muted" } end
    local shown = {}
    for _, pr in state.prs do
      if string.find(string.lower(pr.title .. " " .. pr.subtitle), state.query, 1, true) then
        table.insert(shown, pr)
      end
    end
    if #shown == 0 then return ui.text { "No open pull requests here.", color = "muted" } end
    return ui.list { items = shown, on_select = function(_, _, item) genie.act(item) end }
  end,
}
