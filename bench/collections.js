let nums = [];
for (let i = 0; i < 1000000; i++) {
    nums.push(i);
}
let total = 0;
for (let n of nums) {
    total += n;
}
console.log(total);
