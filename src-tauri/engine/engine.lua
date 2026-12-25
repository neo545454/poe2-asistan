-- PoB2'yi penceresiz çalıştırır. Rust tarafı dosya okuma, zlib ve base64 işlevlerini verir;
-- sonunda dönen işlev her istek için bir kez çağrılır (JSON metni alır, JSON metni verir).
local read_file, inflate, deflate, encode, decode = ...

-- Dosyalar programın içindeki paketten okunur; diske, komuta ve başka programlara erişim yoktur.
local function clean(name) return (name:gsub("\\", "/"):gsub("^%./", ""):gsub("/+", "/"):gsub("^/", "")) end
function loadfile(name)
	local text = read_file(clean(name))
	if not text then return nil, "cannot open " .. name end
	-- PoB dosyalarının ilk satırı "#@" olabilir.
	if text:sub(1, 3) == "\239\187\191" then text = text:sub(4) end
	if text:sub(1, 1) == "#" then text = "--" .. text end
	return loadstring(text, "@" .. name)
end
function dofile(name) return assert(loadfile(name))() end
local function nothing(name) return nil, tostring(name) .. ": No such file or directory" end
io = {
	open = function(name, mode)
		if (mode or "r"):find("[wa+]") then return nothing(name) end
		-- PoB açılışta güncelleme betiğini okur; betik çalıştırılmadığı için boş verilir.
		local text = name == "UpdateCheck.lua" and "" or read_file(clean(name))
		if not text then return nothing(name) end
		local file = {}
		function file:read(what)
			if what ~= "*a" and what ~= "a" then error("desteklenmeyen okuma: " .. tostring(what)) end
			return text
		end
		function file:close() return true end
		return file
	end,
	lines = function(name) error(name .. " okunamaz") end,
	read = function() end, write = function() end,
	stdout = { write = function() end, flush = function() end }, stderr = { write = function() end, flush = function() end },
}
os = { time = os.time, clock = os.clock, date = os.date, difftime = os.difftime, getenv = function() end, remove = nothing, rename = nothing }
package.loadlib = nil
package.loaders = { package.loaders[1], function(name)
	local path = name:gsub("%.", "/")
	for _, try in ipairs({ path .. ".lua", "lua/" .. path .. ".lua", "lua/" .. path .. "/init.lua" }) do
		local chunk, err = loadfile(try)
		if chunk then return chunk end
		if not err:find("^cannot open") then error(err) end
	end
	return "\n\tno file '" .. name .. "'"
end }
package.preload.base64 = function() return { encode = encode, decode = decode } end
package.preload["lua-utf8"] = function()
	return { reverse = string.reverse, gsub = string.gsub, find = string.find, sub = string.sub, match = string.match,
		next = function(_, i, n) return (i or 1) + (n or 1) end }
end
print = function() end
arg = {}

dofile("HeadlessWrapper.lua")
if not build then error("PoB2 açılamadı: " .. tostring(__mainObject__ and __mainObject__.promptMsg)) end
Inflate, Deflate = inflate, deflate
local json = require("dkjson")
local main = __mainObject__.main

local function plain(text) return text and StripEscapes(text) end
local function fail(code) error({ code = code }, 0) end
local function need_build() if not build.calcsTab or not build.calcsTab.mainOutput or not build.loaded_code then fail("no_build") end end


-- Birlikte hesaplanan yeteneklerin adları; karakter açılınca doldurulur.
local counted = {}
local function is_total(name) return name:find("^Best .+ DPS$") or name:find("^Full .+ DPS$") or name == "Necrotic Poison DPS" end
-- Support'ların tetiklediği ek yetenekler PoB2'nin toplamına sürekli kullanılıyormuş gibi girer. Yanıltmasın diye yalnızca seçilenler sayılır.
local function full_dps(output)
	local total = output.FullDPS
	if not total or not next(counted) then return total end
	for _, entry in ipairs(output.SkillDPS or {}) do
		local name = plain(entry.name)
		local owner = is_total(name) and entry.source and entry.source ~= "" and plain(entry.source) or name
		if not is_total(owner) and not counted[owner] then total = total - entry.dps * (entry.count or 1) end
	end
	return math.max(total, 0)
end

-- PoB'daki CompareStatList ile aynı kurallar; metin yerine sayıları döndürür.
local function differences(list, stats, actor, before, after, minion)
	for _, stat in ipairs(stats) do
		if stat.stat and not stat.childStat and stat.stat ~= "SkillDPS" and (not stat.flag or actor.mainSkill.activeEffect.statSet.skillFlags[stat.flag]) then
			local new, old = after[stat.stat] or 0, before[stat.stat] or 0
			if stat.stat == "FullDPS" then new, old = full_dps(after) or 0, full_dps(before) or 0 end
			local diff = new - old
			if stat.stat == "FullDPS" and not after[stat.stat] then diff = 0 end
			if (diff > 0.001 or diff < -0.001) and (not stat.condFunc or stat.condFunc(new, after) or stat.condFunc(old, before)) then
				local scale, base = (stat.pc or stat.mod) and 100 or 1, stat.mod and 100 or 0
				list[#list + 1] = { stat = stat.stat, label = stat.label, format = stat.fmt, before = old * scale - base, after = new * scale - base,
					better = (diff > 0) == not stat.lowerIsBetter, minion = minion }
			end
		end
	end
end

local SUMMARY = { "FullDPS", "CombinedDPS", "TotalEHP", "Life", "EnergyShield", "Mana", "FireResist", "ColdResist", "LightningResist", "ChaosResist", "Armour", "Evasion", "Spirit" }
-- Birlikte hesaplanan yeteneklerin tek tek vuruş DPS'i. PoB2 aynı listeye toplamları (zehir, yanma) ve tetiklenen yetenekleri de ekler.
local function skill_dps(output)
	local list, found = {}, {}
	for _, entry in ipairs(output.SkillDPS or {}) do
		local name = plain(entry.name)
		if counted[name] then
			if not found[name] then
				found[name] = { name = name, dps = 0 }
				list[#list + 1] = found[name]
			end
			found[name].dps = found[name].dps + entry.dps * (entry.count or 1)
		end
	end
	return list
end
local function summary(output)
	local result = {}
	for _, stat in ipairs(SUMMARY) do result[stat] = output[stat] end
	result.FullDPS = full_dps(output)
	local skills = skill_dps(output)
	if #skills > 1 then result.skills = setmetatable(skills, { __jsontype = "array" }) end
	if output.Minion then result.MinionDPS = output.Minion.CombinedDPS end
	return result
end

local function compared(before, after)
	local env, stats = build.calcsTab.mainEnv, {}
	if env.player.mainSkill.minion and before.Minion and after.Minion then
		differences(stats, build.minionDisplayStats, env.minion, before.Minion, after.Minion, true)
	end
	differences(stats, build.displayStats, env.player, before, after)
	return { stats = stats, before = summary(before), after = summary(after) }
end

local function skill_name()
	local skill = build.calcsTab.mainEnv.player.mainSkill
	return skill and skill.activeEffect and skill.activeEffect.grantedEffect.name
end

-- Hesaba katılan yetenekler: PoB2'de "Include in Full DPS" işaretliler, hiçbiri işaretli değilse ana yetenek.
local function chosen_groups()
	local list = {}
	for index, group in ipairs(build.skillsTab.socketGroupList) do
		if group.includeInFullDPS and group.enabled ~= false then list[#list + 1] = index end
	end
	if #list == 0 then list[1] = build.mainSocketGroup end
	return setmetatable(list, { __jsontype = "array" })
end

local function character()
	local skills = {}
	for index, group in ipairs(build.skillsTab.socketGroupList) do
		local label = plain(group.displayLabel)
		if group.enabled ~= false and label and label ~= "<No active skills>" then skills[#skills + 1] = { index = index, label = label } end
	end
	local items = {}
	for _, slot in ipairs(build.itemsTab.orderedSlots) do
		local item = build.itemsTab.items[slot.selItemId]
		if item and not slot.inactive then items[#items + 1] = { slot = slot.slotName, name = plain(item.name), rarity = item.rarity } end
	end
	return { class = build.spec.curClassName, ascendancy = build.spec.curAscendClassName, level = build.characterLevel,
		chosen = chosen_groups(), skillName = skill_name(), skills = skills, items = items, stats = summary(build.calcsTab.mainOutput) }
end

local commands = {}
-- Açık karakterin XML'i ve seçili yeteneği; denemeden sonra buna dönülür.
local source

-- Seçilen her grubun ana yeteneği sayılır.
local function count_chosen()
	counted = {}
	for _, group in ipairs(build.skillsTab.socketGroupList) do
		local skill = group.includeInFullDPS and group.enabled ~= false and group.displaySkillList and group.displaySkillList[group.mainActiveSkill or 1]
		if skill then counted[plain(build.calcsTab.calcs.getActiveSkillDisplayName(skill))] = true end
	end
end

-- chosen: hesaplanacak yeteneklerin sıraları. Boşsa kayıttaki seçim kalır.
local function open_build(xml, chosen)
	build.loaded_code = nil
	loadBuildFromXML(xml, "Asistan")
	if not build.calcsTab or not build.calcsTab.mainOutput or not build.calcsTab.mainOutput.Life then fail("bad_code") end
	build.loaded_code = true
	counted = {}
	local groups, wanted, first = build.skillsTab.socketGroupList, {}, nil
	-- Eski sürümler tek sayı kaydediyordu.
	for _, index in ipairs(type(chosen) == "table" and chosen or { chosen }) do
		if groups[index] then wanted[index], first = true, first or index end
	end
	if first then
		local several = next(wanted, next(wanted)) ~= nil
		for index, group in ipairs(groups) do group.includeInFullDPS = several and wanted[index] or false end
		build.mainSocketGroup = first
		build.buildFlag = true
		runCallback("OnFrame")
	end
	count_chosen()
end

function commands.load(request)
	local xml = request.code
	if not xml:find("^%s*<") then
		local bytes = decode((xml:gsub("-", "+"):gsub("_", "/")))
		xml = bytes and inflate(bytes)
	end
	if not xml or not xml:find("<PathOfBuilding2", 1, true) then fail(xml and xml:find("<PathOfBuilding", 1, true) and "poe1_code" or "bad_code") end
	-- Eski ligin ağacı pakette yok. Etkin ağaç eskiyse hesap yanlış olur; kullanılmayan eski ağaçlar sorun değildir.
	local active, index = tonumber(xml:match("<Tree[^>]-activeSpec=\"(%d+)\"")) or 1, 0
	xml = xml:gsub("(<Spec%s[^>]-treeVersion=\")([^\"]+)", function(head, version)
		index = index + 1
		if version ~= latestTreeVersion then
			if index == active then fail("old_tree") end
			version = latestTreeVersion
		end
		return head .. version
	end)
	open_build(xml, request.skill)
	source = { xml = xml, skill = request.skill }
	return character()
end

-- PoB'daki AddItemTooltip'in karşılaştırma bölümüyle aynı yuva seçimi.
function commands.compare(request)
	need_build()
	local tab = build.itemsTab
	local ok, item = pcall(function() return new("Item"):Item(request.item) end)
	if not ok or not item.base then fail("bad_item") end
	local calc, base = build.calcsTab:GetMiscCalculator()
	local result = { unsupported = {}, slots = {} }
	for _, lines in ipairs({ item.implicitModLines or {}, item.explicitModLines or {} }) do
		for _, line in ipairs(lines) do
			if line.extra or not line.modList then result.unsupported[#result.unsupported + 1] = plain(line.line) end
		end
	end
	if item.base.flask or item.base.charm then
		result.active = true
		local slot = compared(base, calc(item.base.flask and { toggleFlask = item } or { toggleCharm = item }))
		slot.slot = item.base.flask and "Flask" or "Charm"
		result.slots[1] = slot
		return result
	end
	tab:UpdateSockets()
	local env = build.calcsTab.mainEnv
	local weapon_set = env and env.weaponSet or tab.activeItemSet.weaponSet
	for name, slot in pairs(tab.slots) do
		if tab:IsItemValidForSlot(item, name) and not slot.inactive and (not slot.weaponSet or slot.weaponSet == weapon_set) and (slot.weaponSet or slot.shown()) then
			local old = tab.items[slot.selItemId]
			local entry = compared(base, calc({ repSlotName = slot.slotName, repItem = item }))
			entry.slot, entry.label = slot.slotName, plain(slot.label)
			if old then entry.replaced, entry.rarity = plain(old.name), old.rarity end
			result.slots[#result.slots + 1] = entry
		end
	end
	-- En iyi yuva önce: hasar, sonra dayanıklılık.
	local function key(entry) return { entry.after.FullDPS or 0, (entry.after.CombinedDPS or 0) + (entry.after.MinionDPS or 0), entry.after.TotalEHP or 0 } end
	table.sort(result.slots, function(a, b)
		local x, y = key(a), key(b)
		for i = 1, 3 do if x[i] ~= y[i] then return x[i] > y[i] end end
		return a.slot < b.slot
	end)
	return result
end

-- "En çok ne kazandırır?" Her öneri motorda baştan hesaplanır; toplama veya tahmin yapılmaz.
local GOALS = { balanced = { 1, 1 }, dps = { 1, 0.25 }, ehp = { 0.25, 1 } }
local MAX_PATH, MAX_SHOWN, MAX_SUPPORTS = 6, 8, 5

local function damage(output)
	local full = full_dps(output)
	if full and full > 0 then return full end
	return (output.CombinedDPS or 0) + (output.Minion and output.Minion.CombinedDPS or 0)
end
local function ratio(new, old)
	if not old or old <= 0 or old == math.huge or not new or new == math.huge then return 1 end
	return math.max(new / old, 0.01)
end
-- Birkaç yetenek seçiliyse yalnızca toplama bakılmaz: DPS'i yüksek olan ötekileri gölgelemesin diye her birinin kendi artışı da sayılır.
local function damage_gain(output, base)
	local total, old = math.log(ratio(damage(output), damage(base))), skill_dps(base)
	if #old < 2 then return total end
	local new, sum = {}, 0
	for _, skill in ipairs(skill_dps(output)) do new[skill.name] = skill.dps end
	for _, skill in ipairs(old) do sum = sum + math.log(ratio(new[skill.name] or 0, skill.dps)) end
	return (total + sum / #old) / 2
end
local function scorer(goal, base)
	local weight = GOALS[goal] or GOALS.balanced
	return function(output)
		return weight[1] * damage_gain(output, base) + weight[2] * math.log(ratio(output.TotalEHP, base.TotalEHP))
	end
end

-- Oynanamaz hâle getiren değişiklik önerilmez: eksilen direnç, yetmeyen nitelik, ruh veya mana.
local function problems(output, base)
	local found = setmetatable({}, { __jsontype = "array" })
	local function add(kind) if found[#found] ~= kind then found[#found + 1] = kind end end
	for _, element in ipairs({ "Fire", "Cold", "Lightning" }) do
		local new, old = output[element .. "Resist"] or 0, base[element .. "Resist"] or 0
		if new < old and new < 75 then add("resist") end
	end
	for _, attribute in ipairs({ "Str", "Dex", "Int" }) do
		local function missing(o) return math.max((o["Req" .. attribute] or 0) - (o[attribute] or 0), 0) end
		if missing(output) > missing(base) then add("attribute") end
	end
	for _, pool in ipairs({ "SpiritUnreserved", "LifeUnreserved", "ManaUnreserved" }) do
		if (output[pool] or 0) < 0 and (output[pool] or 0) < (base[pool] or 0) then add("reserve") end
	end
	for _, warning in ipairs({ "ManaCostWarningList", "LifeCostWarningList" }) do
		if output[warning] and #output[warning] > (base[warning] and #base[warning] or 0) then add("cost") end
	end
	return found
end
local function playable(output, base) return #problems(output, base) == 0 end

local function best(list, limit)
	table.sort(list, function(a, b) if a.rank ~= b.rank then return a.rank > b.rank end return a.key < b.key end)
	local result = {}
	for i = 1, math.min(limit or MAX_SHOWN, #list) do
		local entry = list[i]
		local shown = compared(entry.base, entry.output)
		for key, value in pairs(entry.show) do shown[key] = value end
		result[i] = shown
	end
	-- dkjson boş tabloyu nesne sanmasın.
	return setmetatable(result, { __jsontype = "array" })
end

local function node_info(node)
	local lines = {}
	for _, line in ipairs(node.sd or {}) do lines[#lines + 1] = plain(line) end
	return { id = node.id, name = plain(node.dn), lines = setmetatable(lines, { __jsontype = "array" }), notable = node.type == "Notable" or node.type == "Keystone" or nil }
end
-- Yoldaki düğümler: önce hedef, sonra değeri olanlar. Nitelik düğümleri yalnızca puan sayısında görünür.
local function node_list(nodes)
	local list = {}
	for _, node in ipairs(nodes) do if not node.isAttribute then list[#list + 1] = node end end
	table.sort(list, function(a, b)
		local x, y = a.type ~= "Normal", b.type ~= "Normal"
		if x ~= y then return x end
		return a.id < b.id
	end)
	for i, node in ipairs(list) do list[i] = node_info(node) end
	return setmetatable(list, { __jsontype = "array" })
end
-- Birlikte uygulamada kullanılan kimlikler; nitelik düğümleri de vardır.
local function ids(nodes) local list = {} for i, node in ipairs(nodes) do list[i] = node.id end return setmetatable(list, { __jsontype = "array" }) end
local function set(nodes) local s = {} for _, node in ipairs(nodes) do s[node] = true end return s end

-- Sökülenler dışında ağaca bağlı kalan düğüm sayısı. İki dal ayrı ayrı sökülebilir ama birlikte sökülünce üçüncüyü koparabilir.
local function connected(spec, removed)
	local seen, queue = {}, {}
	for _, node in pairs(spec.allocNodes) do
		if node.type == "ClassStart" or node.type == "AscendClassStart" then seen[node], queue[#queue + 1] = true, node end
	end
	local i = 1
	while queue[i] do
		local node = queue[i]
		for _, other in ipairs(node.linked) do
			-- Silah setine özel düğümden normal düğüme geçilmez.
			if other.alloc and not removed[other] and not seen[other] and ((node.allocMode or 0) == 0 or node.allocMode == other.allocMode) then
				seen[other], queue[#queue + 1] = true, other
			end
		end
		i = i + 1
	end
	return #queue
end

local improve = {}
function improve.passives(calc, base, score)
	local spec, granted = build.spec, build.calcsTab.mainEnv.grantedPassives or {}
	local additions, removals = {}, {}
	for id, node in pairs(spec.nodes) do
		local path = node.path
		if not node.alloc and path and #path > 0 and #path <= MAX_PATH and node.modKey ~= "" and not granted[id] and not node.ascendancyName
			-- Oyunun ağacında adıyla aranıp bulunabilen düğümler hedef olur; küçükler yolun içinde görünür.
			and (node.type == "Notable" or node.type == "Keystone") and not node.isOnlyWeaponSet and #(node.intuitiveLeapLikesAffecting or {}) == 0 then
			path = spec:GetAllocationPath(node, 0)
			if path and #path <= MAX_PATH then
				local output = calc({ addNodes = set(path) })
				local gain = score(output)
				if gain > 0.0005 and playable(output, base) then additions[#additions + 1] = { node = node, path = path, output = output, gain = gain } end
			end
		elseif node.alloc and node.type ~= "ClassStart" and not node.ascendancyName and not node.isFreeAllocate and (node.allocMode or 0) == 0 and node.depends and #node.depends <= MAX_PATH then
			local fine = true
			for _, other in ipairs(node.depends) do
				if (other.allocMode or 0) ~= 0 or other.type == "Socket" or other.containJewelSocket or other.ascendancyName or granted[other.id] then fine = false end
			end
			if fine then
				local loss = -score(calc({ removeNodes = set(node.depends) }))
				removals[#removals + 1] = { node = node, nodes = node.depends, loss = loss, unmeasured = loss <= 0.0005 }
			end
		end
	end

	local points = {}
	for _, add in ipairs(additions) do
		points[#points + 1] = { rank = add.gain / #add.path, key = add.node.id, base = base, output = add.output,
			show = { points = #add.path, add = node_list(add.path), target = node_info(add.node),
				apply = { kind = "passive", add = ids(add.path), remove = ids({}) } } }
	end

	-- Yer değiştirme: aynı sayıda puanı en az kayıpla boşaltan dallar bulunur, sonuç birlikte hesaplanır.
	table.sort(additions, function(a, b) if a.gain ~= b.gain then return a.gain > b.gain end return a.node.id < b.node.id end)
	table.sort(removals, function(a, b)
		local x, y = a.loss / #a.nodes, b.loss / #b.nodes
		if x ~= y then return x < y end
		return a.node.id < b.node.id
	end)
	local swaps, whole = {}, connected(spec, {})
	for i = 1, math.min(30, #additions) do
		local add, options = additions[i], {}
		local needed = #add.path
		local linked = {}
		for _, node in ipairs(add.path) do for _, other in ipairs(node.linked) do if other.alloc then linked[other] = true end end end
		local function usable(removal)
			for _, node in ipairs(removal.nodes) do if linked[node] then return false end end
			return true
		end
		for _, removal in ipairs(removals) do
			if #removal.nodes >= needed and usable(removal) then options[#options + 1] = { parts = { removal }, loss = removal.loss } end
		end
		local parts, taken, freed, loss = {}, {}, 0, 0
		for _, removal in ipairs(removals) do
			if freed >= needed then break end
			local overlaps = not usable(removal)
			for _, node in ipairs(removal.nodes) do overlaps = overlaps or taken[node] end
			if not overlaps and #parts > 0 then
				local all, count = set(removal.nodes), freed + #removal.nodes
				for node in pairs(taken) do all[node] = true end
				overlaps = connected(spec, all) ~= whole - count
			end
			if not overlaps then
				parts[#parts + 1], freed, loss = removal, freed + #removal.nodes, loss + removal.loss
				for _, node in ipairs(removal.nodes) do taken[node] = true end
			end
		end
		if freed >= needed and #parts > 1 then options[#options + 1] = { parts = parts, loss = loss } end
		for index, option in ipairs(options) do option.index = index end
		table.sort(options, function(a, b) if a.loss ~= b.loss then return a.loss < b.loss end return a.index < b.index end)
		local top
		for j = 1, math.min(3, #options) do
			local nodes, unmeasured = {}, false
			for _, part in ipairs(options[j].parts) do
				unmeasured = unmeasured or part.unmeasured
				for _, node in ipairs(part.nodes) do nodes[#nodes + 1] = node end
			end
			local output = calc({ addNodes = set(add.path), removeNodes = set(nodes) })
			local gain = score(output)
			if gain > 0.0005 and playable(output, base) and (not top or gain > top.rank) then
				top = { rank = gain, key = add.node.id, base = base, output = output,
					show = { points = needed, freed = #nodes, add = node_list(add.path), remove = node_list(nodes), target = node_info(add.node), unmeasured = unmeasured or nil,
						apply = { kind = "passive", add = ids(add.path), remove = ids(nodes) } } }
			end
		end
		if top then swaps[#swaps + 1] = top end
	end
	return { points = best(points), swaps = best(swaps) }
end

local function support_gem(id)
	local data = build.data.gems[id]
	return { level = build.skillsTab:ProcessGemLevel(data), quality = 0, count = 1, enabled = true, enableGlobal1 = true, enableGlobal2 = true, corrupted = false, corruptLevel = 0,
		gemId = id, nameSpec = data.name, skillId = data.grantedEffectId }
end
-- Aynı aileden iki support bir yetenekte birlikte çalışmaz.
local function same_family(a, b) return a.id == b.id or a.gemFamily and a.gemFamily == b.gemFamily end

-- Bir yeteneğin support'ları; bulunanlar result ve kept listelerine eklenir.
local function group_supports(number, several, calc, base, score, goal, result, kept)
	local tab, group = build.skillsTab, build.skillsTab.socketGroupList[number]
	local active, list, used = {}, group and group.gemList or {}, {}
	for _, skill in ipairs(build.calcsTab.mainEnv.player.activeSkillList) do
		if group and skill.socketGroup == group and skill.activeEffect then active[#active + 1] = skill end
	end
	if not active[1] then return end
	local skill_label = several and plain(group.displayLabel) or nil
	local supports = {}
	for index, gem in ipairs(list) do
		if gem.gemData and gem.gemData.grantedEffect.support and gem.enabled then supports[#supports + 1] = index end
	end
	for _, other in ipairs(tab.socketGroupList) do
		for _, gem in ipairs(other.gemList) do if gem.gemData then used[gem.gemData.id] = (used[gem.gemData.id] or 0) + 1 end end
	end
	local function try(index, gem, quick)
		local old = list[index]
		if gem then list[index] = gem else table.remove(list, index) end
		tab:ProcessSocketGroup(group)
		local ok, output = pcall(calc, nil, quick, quick and { fullDPSOnly = true } or nil)
		if gem then list[index] = old else table.insert(list, index, old) end
		tab:ProcessSocketGroup(group)
		if not ok then error(output, 0) end
		return output
	end
	-- Sökülünce değer kaybettirmeyen support'un işini (ek mermi, süre, bekleme) PoB2 ölçmüyordur; değiştirilmesi önerilmez.
	local places = {}
	for _, index in ipairs(supports) do
		if score(try(index)) < -0.0005 then places[#places + 1] = { index = index, gem = list[index] } else kept[#kept + 1] = list[index].gemData.name end
	end
	-- Item'ın verdiği yeteneğin kaç yuvası olduğu bilinmez; onda yalnızca takılı olanlar değiştirilir.
	if #supports < MAX_SUPPORTS and not group.source then places[#places + 1] = { index = #list + 1 } end

	-- Birkaç yetenekte her deneme uzun sürer: önce yalnızca hasara bakılır, en iyiler baştan hesaplanır.
	local quick, candidates = several and goal ~= "ehp", {}
	for id, data in pairs(build.data.gems) do
		local effect = data.grantedEffect
		local level = effect.levels and effect.levels[1] and effect.levels[1].levelRequirement or 1
		local fits = effect.support and not effect.legacy and not effect.hidden and not effect.fromItem and not effect.fromTree and level <= build.characterLevel and not (effect.isLineage and used[id])
		if fits then
			fits = false
			for _, skill in ipairs(active) do fits = fits or calcLib.canGrantedEffectSupportActiveSkill(effect, skill) end
		end
		if fits then
			for _, place in ipairs(places) do
				local clash = false
				for _, index in ipairs(supports) do
					if index ~= place.index and same_family(data, list[index].gemData) then clash = true end
				end
				if not clash and not (place.gem and place.gem.gemData.id == id) then
					candidates[#candidates + 1] = { id = id, place = place, gain = quick and score(try(place.index, support_gem(id), true)) or 0 }
				end
			end
		end
	end
	if quick then
		table.sort(candidates, function(a, b)
			if a.gain ~= b.gain then return a.gain > b.gain end
			if a.id ~= b.id then return a.id < b.id end
			return a.place.index < b.place.index
		end)
	end
	local tops = {}
	for i = 1, quick and math.min(30, #candidates) or #candidates do
		local id, place = candidates[i].id, candidates[i].place
		if not quick or candidates[i].gain > 0.0005 then
			local data, output = build.data.gems[id], try(place.index, support_gem(id))
			local gain = score(output)
			if gain > 0.0005 and playable(output, base) and (not tops[id] or gain > tops[id].rank) then
				tops[id] = { rank = gain, key = id .. number, base = base, output = output,
					show = { gem = data.name, about = plain(data.grantedEffect.description), replaced = place.gem and place.gem.gemData.name, lineage = data.grantedEffect.isLineage and true or nil, skill = skill_label,
						apply = { kind = "support", gem = id, group = number, index = place.gem and place.index or nil } } }
			end
		end
	end
	for _, entry in pairs(tops) do result[#result + 1] = entry end
end

function improve.supports(calc, base, score, goal)
	local chosen, result, kept = chosen_groups(), {}, {}
	for _, number in ipairs(chosen) do group_supports(number, #chosen > 1, calc, base, score, goal, result, kept) end
	return { supports = best(result, #chosen > 1 and 12 or nil), kept = setmetatable(kept, { __jsontype = "array" }) }
end

-- Takılı item'ın oyunun kopyaladığı biçimdeki metni; pazar araması bundan kurulur.
local function item_text(item)
	local head = { "Item Class: " .. (item.type or ""), "Rarity: Rare", plain(item.title or item.name), item.baseName }
	local values, mods = {}, {}
	local function value(label, amount, unit) if amount and amount > 0 then values[#values + 1] = label .. ": " .. amount .. (unit or "") end end
	value("Quality", item.quality, "%")
	local armour, weapon = item.armourData, item.weaponData and item.weaponData[1]
	if armour then
		value("Armour", armour.Armour)
		value("Evasion Rating", armour.Evasion)
		value("Energy Shield", armour.EnergyShield)
		value("Runic Ward", armour.Ward)
	end
	if weapon then
		for _, kind in ipairs({ "Physical", "Fire", "Cold", "Lightning", "Chaos" }) do
			local low, high = weapon[kind .. "Min"] or 0, weapon[kind .. "Max"] or 0
			if high > 0 then values[#values + 1] = string.format("%s Damage: %d-%d", kind, low, high) end
		end
		value("Critical Hit Chance", weapon.CritChance, "%")
		value("Attacks per Second", weapon.AttackRate)
	end
	value("Spirit", item.spiritValue)
	for _, part in ipairs({ { item.enchantModLines, "enchant" }, { item.runeModLines, "rune" }, { item.implicitModLines, "implicit" }, { item.explicitModLines } }) do
		for _, line in ipairs(part[1] or {}) do
			local text = itemLib.formatModLine(line, false, true)
			local kind = part[2] or line.fractured and "fractured" or line.desecrated and "desecrated" or line.crafted and "crafted"
			if text and not line.disabled then for one in plain(text):gmatch("[^\n]+") do mods[#mods + 1] = one .. (kind and " (" .. kind .. ")" or "") end end
		end
	end
	local sections = { table.concat(head, "\n") }
	if values[1] then sections[#sections + 1] = table.concat(values, "\n") end
	if mods[1] then sections[#sections + 1] = table.concat(mods, "\n") end
	if item.corrupted then sections[#sections + 1] = "Corrupted" end
	return table.concat(sections, "\n--------\n")
end

-- Takılı her rare item'a, o item türünde çıkabilen ve üstünde olmayan özellikler tek tek eklenir.
function improve.items(calc, base, score)
	local rows, equipped = {}, setmetatable({}, { __jsontype = "object" })
	local function shape(line) return (plain(line):gsub("%([%d%.%-]+%)", "#"):gsub("%d+%.?%d*", "#"):gsub("[+%-]", ""):lower()) end
	for _, slot in ipairs(build.itemsTab.orderedSlots) do
		local item = build.itemsTab.items[slot.selItemId]
		if item and item.rarity == "RARE" and item.base and not slot.inactive and not item.base.flask and not item.base.charm and not slot.nodeId
			and (not slot.weaponSet or slot.weaponSet == (build.calcsTab.mainEnv.weaponSet or build.itemsTab.activeItemSet.weaponSet)) then
			local present, tiers = {}, {}
			for _, line in ipairs(item.explicitModLines) do present[shape(line.line)] = true end
			for id, mod in pairs(build.data.itemMods.Item) do
				if (mod.type == "Prefix" or mod.type == "Suffix") and mod.level <= build.characterLevel and item:GetModSpawnWeight(mod) > 0 then
					local old = tiers[mod.group]
					if not old or mod.level > old.level or mod.level == old.level and id < old.id then tiers[mod.group] = { level = mod.level, id = id, mod = mod } end
				end
			end
			local raw = item:BuildRaw()
			equipped[slot.slotName] = item_text(item)
			local found = {}
			for group, tier in pairs(tiers) do
				local lines, known = {}, false
				for _, line in ipairs(tier.mod) do
					known = known or present[shape(line)]
					-- Zarın ortası: en iyi değere göre hesaplanırsa kazanç abartılır.
					lines[#lines + 1] = (line:gsub("%((%-?[%d%.]+)%-(%-?[%d%.]+)%)", function(low, high)
						local middle = (tonumber(low) + tonumber(high)) / 2
						return low:find("%.") and string.format("%.1f", middle) or tostring(math.floor(middle))
					end))
				end
				if not known then
					local ok, changed = pcall(function() return new("Item"):Item(raw .. "\n" .. table.concat(lines, "\n")) end)
					if ok and changed.base then
						local output = calc({ repSlotName = slot.slotName, repItem = changed })
						local gain = score(output)
						if gain > 0.0005 then
							local slots = { slot.slotName }
							found[#found + 1] = { rank = gain, key = slot.slotName .. group, base = base, output = output,
								show = { slots = slots, affix = tier.mod.type, lines = lines, apply = { kind = "item", slots = slots, affix = tier.mod.type, lines = lines } } }
						end
					end
				end
			end
			-- Aynı özellik birkaç yuvada aynı kazancı veriyorsa tek satırda gösterilir.
			for _, entry in ipairs(found) do
				local key = table.concat(entry.show.lines, "\n") .. string.format("|%.4f", entry.rank)
				if rows[key] then table.insert(rows[key].show.slots, slot.slotName) else rows[key] = entry end
			end
		end
	end
	local result = {}
	for _, entry in pairs(rows) do result[#result + 1] = entry end
	return { items = best(result, 12), equipped = equipped }
end

function commands.improve(request)
	need_build()
	local run = improve[request.part]
	if not run then fail("engine") end
	local calc, base = build.calcsTab:GetMiscCalculator()
	return run(calc, base, scorer(request.goal, base), request.goal)
end

local function array(list) return setmetatable(list, { __jsontype = "array" }) end
local KINDS = { Notable = "notable", Keystone = "keystone", Socket = "socket", ClassStart = "start" }

-- Haritada çizilecek ağaç. Yükselme (ascendancy) pasifleri ayrı puanla alındığı için, bu karakterin ulaşamadığı kilitli pasifler
-- ve puanla alınmayan görev ödülleri de seçilemeyeceği için gösterilmez.
function commands.tree()
	need_build()
	local spec, nodes, edges, shown = build.spec, {}, {}, {}
	for id, node in pairs(spec.nodes) do
		local reachable = node.type == "ClassStart" or (node.alloc or node.path) and #node.linked > 0
		if node.x and node.group and not node.ascendancyName and reachable and node.type ~= "OnlyImage" and node.type ~= "Mastery" then
			local info = node_info(node)
			shown[id] = true
			nodes[#nodes + 1] = { id = id, x = math.floor(node.x + 0.5), y = math.floor(node.y + 0.5), name = info.name, lines = info.lines,
				kind = KINDS[node.type] or node.isAttribute and "attribute" or "small", taken = node.alloc and true or nil }
		end
	end
	-- Çizgi: iki pasif; yaysa dairenin ortası da yazılır. Hesap PoB2'nin BuildConnector'ıyla aynıdır.
	local radii = spec.tree.orbitRadii
	for id, node in pairs(spec.tree.nodes) do
		for _, connection in pairs(shown[id] and node.connections or {}) do
			local other = shown[connection.id] and connection.id ~= id and spec.tree.nodes[connection.id]
			if other and not node.classesStart and not other.classesStart then
				local edge = { id, other.id }
				local radius = connection.orbit ~= 0 and radii[math.abs(connection.orbit) + 1]
				if radius then
					local dx, dy = other.x - node.x, other.y - node.y
					local distance = math.sqrt(dx * dx + dy * dy)
					if distance > 0 and distance < radius * 2 then
						local side = math.sqrt(radius * radius - distance * distance / 4) * (connection.orbit > 0 and 1 or -1)
						edge[3], edge[4] = node.x + dx / 2 + side * dy / distance, node.y + dy / 2 - side * dx / distance
					end
				elseif node.g == other.g and node.o == other.o then
					edge[3], edge[4] = node.group.x, node.group.y
				end
				edges[#edges + 1] = array(edge)
			end
		end
	end
	return { nodes = array(nodes), edges = array(edges) }
end

-- Haritada tıklanan pasif: en kısa yolu ve yalnız başına kazandıracağı.
function commands.node(request)
	need_build()
	local spec = build.spec
	local node = spec.nodes[request.id]
	local path = node and not node.alloc and not node.ascendancyName and not node.isOnlyWeaponSet and node.path and spec:GetAllocationPath(node, 0)
	if not path or #path == 0 then fail("no_path") end
	local calc, base = build.calcsTab:GetMiscCalculator()
	local result = compared(base, calc({ addNodes = set(path) }))
	result.points, result.add, result.target = #path, node_list(path), node_info(node)
	result.apply = { kind = "passive", add = ids(path), remove = ids({}) }
	return result
end

-- Seçilen önerileri açık karaktere uygular. Birlikte uygulanamayanların sıra numaraları skipped listesine eklenir.
local MAX_AFFIXES = 3
local apply = {}
function apply.passive(changes, skipped, goal, base)
	local spec, fresh = build.spec, {}
	-- Önce bütün sökmeler: yeni yollar kalan ağaçtan hesaplanır.
	for _, change in ipairs(changes) do
		for _, id in ipairs(change.remove) do
			local node = spec.nodes[id]
			if node and node.alloc then spec:DeallocNode(node) end
		end
	end
	for _, change in ipairs(changes) do
		-- Yol hedeften köke doğru sıralıdır; ağaca bitişik uçtan başlanır.
		for i = #change.add, 1, -1 do
			local node = spec.nodes[change.add[i]]
			if node and not node.alloc and node.path then
				local path = { unpack(node.path) }
				spec:AllocNode(node)
				for _, taken in ipairs(path) do if taken.isAttribute then fresh[#fresh + 1] = taken.id end end
			end
		end
		local target = spec.nodes[change.add[1]]
		if not target or not target.alloc then skipped[#skipped + 1] = change.number end
	end
	if #fresh == 0 then return end
	-- Yoldaki nitelik düğümlerinin hepsine, sonuçta en iyi olan nitelik verilir.
	return function()
		local score, top = scorer(goal, base), nil
		local function choose(index)
			for _, id in ipairs(fresh) do spec:SwitchAttributeNode(id, index) end
			spec:BuildAllDependsAndPaths()
		end
		for index = 1, 3 do
			choose(index)
			local _, output = build.calcsTab:GetMiscCalculator()
			local bad, gain = #problems(output, base), score(output)
			if not top or bad < top.bad or bad == top.bad and gain > top.gain + 1e-9 then top = { index = index, bad = bad, gain = gain } end
		end
		choose(top.index)
		return { name = plain(spec.nodes[fresh[1]].dn), count = #fresh }
	end
end

function apply.support(changes, skipped)
	local tab, changes_by_group = build.skillsTab, {}
	for _, change in ipairs(changes) do
		local number = change.group or build.mainSocketGroup
		local group = tab.socketGroupList[number]
		local list, changed = group and group.gemList or {}, changes_by_group[number] or {}
		changes_by_group[number] = changed
		local data, count, clash = build.data.gems[change.gem], 0, false
		for index, gem in ipairs(list) do
			if gem.gemData and gem.gemData.grantedEffect.support and gem.enabled then
				count = count + 1
				if index ~= change.index and same_family(data, gem.gemData) then clash = true end
			end
		end
		local index = change.index
		if clash or not group or (index and (changed[index] or not list[index])) or (not index and count >= MAX_SUPPORTS) then
			skipped[#skipped + 1] = change.number
		else
			index = index or #list + 1
			list[index], changed[index] = support_gem(change.gem), true
			tab:ProcessSocketGroup(group)
		end
	end
end

function apply.item(changes, skipped, placed)
	local tab, used = build.itemsTab, {}
	for _, change in ipairs(changes) do
		local done = false
		for _, name in ipairs(change.slots) do
			local slot, key = tab.slots[name], name .. change.affix
			local item = slot and tab.items[slot.selItemId]
			if not done and item and (used[key] or 0) < MAX_AFFIXES then
				local changed = new("Item"):Item(item:BuildRaw() .. "\n" .. table.concat(change.lines, "\n"))
				tab:AddItem(changed, true)
				slot:SetSelItemId(changed.id)
				used[key], done = (used[key] or 0) + 1, true
				placed[#placed + 1] = { number = change.number, slot = name }
			end
		end
		if not done then skipped[#skipped + 1] = change.number end
	end
end

-- Öneriler birlikte uygulanır ve çıkan build baştan yüklenip hesaplanır: gösterilen sonuç, verilen kodun sonucudur.
function commands.apply(request)
	need_build()
	local _, base = build.calcsTab:GetMiscCalculator()
	local points = build.spec:CountAllocNodes()
	local skipped, attributes, xml, after, used = setmetatable({}, { __jsontype = "array" }), nil, nil, nil, nil
	-- Hangi item özelliğinin hangi yuvaya eklendiği; maliyet hesabı kullanır.
	local placed = setmetatable({}, { __jsontype = "array" })
	local ok, err = pcall(function()
		local kinds = { passive = {}, support = {}, item = {} }
		for number, change in ipairs(request.changes) do
			change.number = number
			table.insert(kinds[change.kind], change)
		end
		apply.item(kinds.item, skipped, placed)
		apply.support(kinds.support, skipped)
		local finish = apply.passive(kinds.passive, skipped, request.goal, base)
		attributes = finish and finish()
		used = build.spec:CountAllocNodes()
		build.buildFlag = true
		runCallback("OnFrame")
		xml = build:SaveDB("code")
		if not xml then fail("engine") end
		open_build(xml)
		_, after = build.calcsTab:GetMiscCalculator()
	end)
	-- Karakter her durumda eski hâline döner.
	open_build(source.xml, source.skill)
	if not ok then error(err, 0) end
	table.sort(skipped)
	local result = compared(base, after)
	result.skipped, result.placed, result.attributes, result.points = skipped, placed, attributes, used - points
	result.problems = problems(after, base)
	result.code = encode(deflate(xml)):gsub("+", "-"):gsub("/", "_")
	return result
end

--- PoB'nin kodun içine kaydettiği değerlerle karşılaştırma testi için bütün sonuçlar.
function commands.stats()
	need_build()
	local all = {}
	for name, value in pairs(build.calcsTab.mainOutput) do
		if type(value) == "number" then all[name] = value end
	end
	return all
end

return function(text)
	local request = json.decode(text)
	local ok, result = xpcall(function() return commands[request.cmd](request) end, function(e)
		return type(e) == "table" and e or { code = "engine", message = tostring(e) }
	end)
	return json.encode(ok and { ok = result } or { error = result })
end
