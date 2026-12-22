-- Quick notes, kept in a database of their own. Enter saves what is typed, search finds it.
local function add(text)
  text = string.match(text or "", "^%s*(.-)%s*$")
  if text == "" then return false end
  genie.db.exec("insert into notes (body, at) values (?, ?)", text, os.time())
  return true
end

local function items(limit)
  local out = {}
  for i, note in genie.db.query("select id, body, at from notes order by id desc limit ?", limit) do
    out[i] = {
      id = tostring(note.id), kind = "text", value = note.body, title = note.body, icon = "✎",
      accessory = os.date("%d %b", note.at),
    }
  end
  return out
end

return {
  title = "Notes",
  schema = { "create table notes (id integer primary key, body text not null, at integer not null)" },
  source = { items = function() return items(500) end },
  commands = {
    { name = "note", title = "Add note", tool = "Saves a note. arg: its text",
      run = function(_, arg)
        if add(arg) then return "Saved." end
        genie.open_extension("notes")
        return "Nothing to save yet."
      end },
  },
  input = {
    label = "Note", icon = "✎", color = "yellow",
    placeholder = "Write a note…", submit_label = "Save",
    on_submit = function(_, text, _, item)
      if add(text) then
        genie.set_input("")
      elseif item then
        genie.act(item)
      end
      return true
    end,
  },
  keys = {
    { key = "cmd-backspace", title = "Delete note",
      when = function(_, item) return item ~= nil end,
      run = function(_, item) genie.db.exec("delete from notes where id = ?", tonumber(item.id)) end },
  },
  view = function()
    local notes = items(200)
    if #notes == 0 then return ui.text { "No notes yet. Type one and press enter.", color = "muted" } end
    return ui.list { items = notes, on_select = function(_, _, item) genie.act(item) end }
  end,
}
