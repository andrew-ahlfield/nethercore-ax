-- A local match pauses while this is open. An online match keeps running. Use the
-- launcher editor with the actual local seat order and no invitation or
-- assignment actions.
local s
return function(event, p)
    if p.results then return results(event, p) end
    if event == 'open' then
        s = {focus='resume'}
        return
    end
    local state = if p.online then 'Match continues' else 'Paused'
    local rows = {n=0}
    widgets.row(rows, nil, '', 0, 0, 480, 270, 480, 270)
    local function line(id, text, top, x, w, group)
        widgets.row(rows, id, text, x or 12, top, w or 456, 20, 468, 270, nil, group)
        if id then rows[rows.n][6] = 0x182e45ff end
    end
    if s.guide then
        local request = controls(s, p.bindings, p.players, false, line, rows, event, p.x, p.y)
        if event == 'paint' then
            if p.message ~= '' then
                line(nil, p.message, 225)
            elseif p.bindings.handoff then
                line(nil, 'Editing saved controls. F2 lent right mouse to P'..p.bindings.mouse, 225)
            end
            line(nil, if p.bindings.listening then state..'    Esc Cancel' else state..'    Up / Down   Enter Select   Esc Back', 246)
            return nil, rows
        end
        if request == 'return' then
            s = {focus='controls'}
            return
        end
        return request
    end
    if s.sound then
        local sound = p.sound
        local function channel(id, title, y)
            local level, muted = sound[id], sound[id..'Muted']
            line(nil, title..'    '..level..'%'..(if muted then '    Muted' else ''), y)
            local function bar(w, color)
                widgets.row(rows, nil, '', 232, y+7, w, 6, 468, 270)
                rows[rows.n][6] = color
            end
            bar(220, 0x23384dff)
            if level > 0 then
                bar(level*220//100, if muted or sound.muted then 0x607387ff else 0x41cebcff)
            end
            line(id..'Down', 'Lower   -10%', y+21, 12, 144, id)
            line(id..'Up', 'Raise   +10%', y+21, 168, 144, id)
            line(id..'Mute', if muted then 'Unmute' else 'Mute', y+21, 324, 144, id)
        end
        line(nil, 'Sound    '..state, 4)
        channel('music', 'Music', 30)
        channel('sfx', 'SFX', 82)
        line('master', if sound.muted then 'All sound muted    F9 Unmute' else 'F9 Mute all sound', 134)
        if sound.device == 'unavailable' then
            line('reconnect', 'Sound unavailable    Reconnect audio device', 158)
        elseif sound.device == 'connecting' then
            line(nil, 'Sound connecting...', 158)
        end
        if p.message ~= '' then line(nil, p.message, 182) end
        line('back', 'Back    Return to main page', 208)
        line(nil, 'Left/Right Adjust   Up/Down Move   Enter   Esc Back', 234)
        if event == 'paint' then
            rows[widgets.resolve(rows, s, nil, nil, 'master')][6] = 0x154283ff
            return nil, rows
        end
        if event == 'Escape' then
            s = {focus='sound'}
            return
        end
        local id = widgets.update(rows, s, event, p.x, p.y, 'master')
        if id == 'back' then
            s = {focus='sound'}
            return
        end
        if id == 'master' or id == 'reconnect' then return {binding=id} end
        local group = s.group
        if not group then return end
        if event == 'Left' or id == group..'Down' then
            sound[group] = if sound[group] <= 10 then 0 else sound[group]-10
        elseif event == 'Right' or id == group..'Up' then
            sound[group] = if sound[group] >= 90 then 100 else sound[group]+10
        elseif id == group..'Mute' then
            sound[group..'Muted'] = not sound[group..'Muted']
        else
            return
        end
        return {binding='levels', levels=sound}
    end
    if s.help then
        local g = p.bindings
        local function key(n)
            return (if g['f'..n] then 'Ctrl+' else '')..'F'..n
        end
        local lines = {
            key(1)..' Menu    '..key(3)..(if p.online then ' Connection details' else ' Monitor')..'    '..key(4)..' Copy',
            if g.f1 or g.f3 or g.f4 then 'Ctrl shown when the game uses the key alone.' else 'Start Menu. If the game uses it, Start+Select.',
            'F8 Reconnect gamepads',
            (if p.sound then 'F9 Sound    ' else '')..'F10 Canvas scale    F11 Fullscreen',
            if p.online then 'Esc Disconnect' else 'F5 Restart (pad Select after a result)    Esc Launcher',
            'Ctrl+F8 Free grabbed mouse    Click or F8 to resume',
        }
        if g.transfer then lines[#lines+1] = 'F2 Pass right mouse (now P'..g.mouse..')' end
        line(nil, 'Shortcuts during play    '..state, 4)
        for i = 1, #lines do line(nil, lines[i], 12+i*22) end
        line('back', 'Back', 208)
        line(nil, 'Enter Select   Esc Back', 234)
        if event == 'paint' then
            rows[widgets.resolve(rows, s)][6] = 0x154283ff
            return nil, rows
        end
        if event == 'Escape' or widgets.update(rows, s, event, p.x, p.y) then s = {focus='help'} end
        return
    end
    local choices = {{'resume', 'Resume'}}
    local function add(id, label) choices[#choices+1] = {id, label} end
    if not p.online then add('rematch', 'Restart') end
    add('controls', 'Controls')
    if p.sound then add('sound', 'Sound') end
    add('help', 'Shortcuts')
    if p.online then
        add('quit', 'Leave match')
    elseif p.exits then
        add('launcher', 'AX launcher')
        add('quit', 'Quit')
    else
        add('quit', 'Quit to My games')
    end
    local note = if p.online or p.warning then 12 else 0
    rows.n = 0
    local y = card.open(rows, if p.online then 'Menu' else 'Paused', 40 + #choices*24 + note + 22)
    y = card.buttons(rows, choices, y)
    if note > 0 then
        card.center(rows, p.warning or 'The match continues.', y, card.dim, 8, 0, 480)
        y += note
    end
    card.center(rows, 'A / Enter Select    B / Esc Resume', y+3, card.dim)
    if event == 'paint' then return card.paint(rows, s) end
    local id = if event == 'Escape' then 'resume' else widgets.update(rows, s, event, p.x, p.y)
    if id == 'controls' then
        s = {playing=true, guide=if p.online then 'peer' else 'local'}
        return {binding='show', seat=1}
    end
    if id == 'sound' then
        s = {sound=true, focus='musicDown', group='music'}
        return
    end
    if id == 'help' then
        s = {help=true, focus='back'}
        return
    end
    if id == 'resume' then return {binding='close'} end
    if id then return {binding=id} end
end
