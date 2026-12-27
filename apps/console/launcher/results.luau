-- The match has a confirmed result. The last picture stays visible behind the
-- card, and the cartridge keeps running with neutral input.
local s
local white, dim, mint = card.white, card.dim, card.mint

return function(event, p)
    local r = p.results
    if event == 'open' then
        -- Leaving ends an online match for everyone, so never focus it first.
        s = {focus=if p.online then 'close' else 'rematch'}
        return
    end
    local rows = {n=0}
    local count = #r.scores
    local columns = if count == 0 then 1 elseif count <= 2 then count elseif count <= 8 then 2 else 4
    local lines = (count+columns-1)//columns
    local big = count <= 2
    local pitch = if big then 38 else 14
    local choices = if p.online
        then {{'close', 'Stay in the match'}, {'quit', 'Leave match'}}
        else {{'rematch', 'Rematch'}, {'close', 'Back to game'}, {'quit', if p.exits then 'Quit' else 'Quit to My games'}}
    local note = if p.online then 24 else 0
    local y = card.open(rows, r.title, 40 + lines*pitch + (if count > 0 then 8 else 0) + #choices*24 + note + 22)
    for i = 1, count do
        local score = r.scores[i]
        local cell = (card.width-32)//columns
        local x = card.left+16 + ((i-1)%columns)*cell
        local row = y + ((i-1)//columns)*pitch
        local ink = if score.won then mint else white
        if big then
            card.center(rows, score.name, row, if score.won then mint else dim, 8, x, cell)
            card.center(rows, score.value, row+13, ink, 16, x, cell)
        else
            card.center(rows, score.name..'  '..score.value, row, ink, 8, x, cell)
        end
    end
    y = card.buttons(rows, choices, y + lines*pitch + (if count > 0 then 8 else 0))
    if p.online then
        card.center(rows, 'To rematch, leave and host again.', y, dim)
        card.center(rows, 'Leaving ends it for everyone.', y+11, dim)
        y += note
    end
    card.center(rows, if p.online then 'A / Enter Select    B / Esc Stay' else 'A / Enter Select    B / Esc Back', y+3, dim)

    if event == 'paint' then return card.paint(rows, s) end
    local id = if event == 'Escape' then 'close'
        elseif event == 'Rematch' and not p.online then 'rematch'
        else widgets.update(rows, s, event, p.x, p.y)
    if id then return {binding=id} end
end
