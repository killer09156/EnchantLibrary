# Enchant Library 📚 مكتبة التطوير

A native [Sunrise](https://github.com/) mod for **Starling 0.9.3** (Minecraft 26.3).
مود أصلي لعميل **Starling 0.9.3** (Minecraft 26.3).

Tired of hunting for a villager who sells the exact enchanted book you want?
Craft an **Enchant Library** block, place it at home, and pick the enchantment
yourself — it goes straight onto the tool in your hand, at max level, for
**3 XP levels**.

تعبت من تدوير قروي يبيع كتاب التطوير اللي تبيه بالضبط؟
اصنع بلوك **مكتبة التطوير** وحطه في البيت، واختر التطوير بنفسك —
ينحط مباشرة على الأداة اللي بيدك، بأعلى مستوى، مقابل **3 مستويات خبرة**.

## Recipe — الوصفة

8 obsidian around 1 diamond:
8 أوبسيديان حول 1 دايموند:

```
O O O
O D O
O O O
```

O = Obsidian (أوبسيديان), D = Diamond (دايموند)

## How to use — طريقة الاستخدام

1. Craft the library block and place it at home.
   اصنع بلوك المكتبة وحطه في البيت.
2. Hold the tool or armor in your main hand and click the block.
   The first click **only opens the menu** — nothing is selected.
   امسك الأداة أو الدرع بيدك واضغط على البلوك.
   أول ضغطة **تفتح القائمة بس**، بدون أي اختيار.
3. Click again to select the first enchantment. Each further click
   moves the selection down one row.
   اضغط مرة ثانية عشان تختار أول تطوير، وكل ضغطة بعدها
   تنزّل الاختيار واحد.
4. Wait **4 seconds** without clicking: the selected enchantment is
   applied at **max level** and **3 XP levels** are deducted.
   If you never selected anything, the menu just closes — no charge.
   انتظر **4 ثواني** بدون ضغط: بيتطبق التطوير المختار
   **بأعلى مستوى** وينخصم **3 مستويات خبرة**.
   وإذا ما اخترت شيء، تقفل القائمة بس بدون خصم.
5. **Sneak + click** cancels the menu — no apply, no charge, and it
   does not remove enchantments already on the tool.
   **الانحناء + ضغطة** يلغي القائمة: لا تطبيق ولا خصم،
   وما يزيل التطويرات الموجودة على الأداة أصلًا.

## Details — تفاصيل

- The menu only lists enchantments suitable for the item in your hand
  (sword, axe, pickaxe, shovel, hoe, bow, crossbow, trident, fishing rod,
  shears, helmet, chestplate, leggings, boots, elytra, shield).
  القائمة تعرض بس التطويرات المناسبة للأداة اللي ماسكها
  (سيف، فأس، معول، مجرفة، Hoe، قوس، Crossbow، Trident، صنارة، مقص،
  خوذة، صدرية، بنطلون، حذاء، Elytra، درع).
- Enchantment names are shown in English, like the game (e.g. `Sharpness V`).
  أسماء التطويرات بالإنجليزية مثل اللعبة (مثل `Sharpness V`).
- **Conflicting enchantments are allowed together** — e.g.
  Silk Touch + Fortune on one pickaxe, Infinity + Mending on one bow.
  **التطويرات المتعارضة مسموحة مع بعض** — مثل
  Silk Touch + Fortune على نفس المعول، وInfinity + Mending على نفس القوس.
- No curses in the list. — ما فيه لعنات في القائمة.
- XP is charged only after the enchantment is successfully applied.
  If you have less than 3 levels, or the enchantment is already at max,
  nothing is applied and nothing is charged.
  الخصم يصير بس بعد نجاح التطبيق. إذا خبرتك أقل من 3 مستويات،
  أو التطوير موجود أصلًا بأعلى مستوى، ما يتطبق شيء وما ينخصم شيء.

## Install — التثبيت

1. Download `enchant_library.smod` from the
   [Releases](https://github.com/killer09156/EnchantLibrary/releases) page.
   نزّل ملف `enchant_library.smod` من صفحة
   [الإصدارات](https://github.com/killer09156/EnchantLibrary/releases).
2. Open the file with Starling to import it.
   افتح الملف بـ Starling عشان يستورده.
3. Go to **Options > Mods > Compile**, then restart the game.
   روح **Options > Mods > Compile**، ثم أعد تشغيل اللعبة.

## Version — النسخة

v0.1.2 — tested working on Starling 0.9.3 (Android tablet).
v0.1.2 — مجرّبة وشغالة على Starling 0.9.3 (تابلت أندرويد).
