-- A countdown in the menu bar: `/timer 10 tea` notifies you in ten minutes.
local function left(state)
  local s = math.max(0, state.ends - os.time())
  return string.format("%d:%02d", s // 60, s % 60)
end

return {
  title = "Timer",
  state = { ends = 0, label = "" },
  persist = { "ends", "label" },
  commands = {
    { name = "timer", title = "Start timer",
      tool = "Starts a countdown, replacing any other. arg: minutes, then an optional label, such as `10 tea`",
      run = function(state, arg)
        local minutes, label = string.match(arg or "", "^%s*([%d%.]+)%s*(.-)%s*$")
        minutes = tonumber(minutes)
        if not minutes or minutes <= 0 or minutes > 1440 then
          return "Say for how many minutes, such as /timer 10 tea"
        end
        state.ends = os.time() + math.ceil(minutes * 60)
        state.label = label
        return "Timer set for " .. os.date("%H:%M", state.ends) .. "."
      end },
    { name = "stop-timer", title = "Stop timer", tool = "Stops the countdown",
      run = function(state)
        state.ends = 0
        return "Timer stopped."
      end },
  },
  widget = {
    place = "menubar",
    every = 1,
    refresh = function(state)
      if state.ends > 0 and os.time() >= state.ends then
        state.ends = 0
        genie.notify(state.label ~= "" and "Time is up: " .. state.label or "Time is up")
      end
    end,
    view = function(state) return ui.text(state.ends > 0 and "⏱ " .. left(state) or "") end,
  },
}
