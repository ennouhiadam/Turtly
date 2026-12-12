nums = {}
for i = 0, 999999 do
    table.insert(nums, i)
end
total = 0
for _, n in ipairs(nums) do
    total = total + n
end
print(total)
