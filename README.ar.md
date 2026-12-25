<!--
Draft of the page for version 1. Not published. The same content as README.md, written for readers in Arabic.
OWNER    the name of the GitHub account
REPEAT   the same marks as in README.md, see LOOK.md, chapter 6. When no REPEAT is left, delete this comment.
Three rules, because GitHub sets the direction of each paragraph by its first letter:
- every paragraph, title and list entry starts with an Arabic word
- every code and command stands in <code dir="ltr">, or 2E+12 is shown as 12+2E
- blocks of code stand outside of <div dir="rtl">
-->

<p align="center"><img src="docs/pictures/icon.svg" width="88" height="88" alt=""></p>

<h1 align="center">NoMangle</h1>

<p align="center" dir="rtl"><b>عدّل ملف CSV في إكسل، ولن يتغيّر فيه إلا ما غيّرته أنت.</b></p>

<p align="center"><a href="README.md">English</a> · العربية</p>

<!-- REPEAT 1: the film (movie/SCRIPT.md) takes the place of this drawing -->
<p align="center"><img src="docs/pictures/main-ar.png" width="820" alt="قائمة أسعار مفتوحة في إكسل، وأمامها نافذة NoMangle: تغيّرت خليتان، ولم يُحفظ شيء في ملف CSV بعد. وفي القائمة الصف والاسم والعمود والقيمة القديمة والجديدة."></p>

<div dir="rtl">

بإعداداته المعتادة، يغيّر إكسل ملف CSV بمجرد فتحه: الرمز <code dir="ltr">0104</code> يصبح <code dir="ltr">104</code>، والباركود <code dir="ltr">2000000001041</code> يصبح <code dir="ltr">2E+12</code>، والمقاس <code dir="ltr">1-2</code> يصبح تاريخًا، وقد تتحوّل الحروف العربية إلى رموز غريبة. ثم تضغط «حفظ»، فيدخل ذلك كله إلى ملفك.

أما NoMangle فيفتح الملف في إكسل الموجود على جهازك، وكل قيمة فيه كما هي. تعمل وتحفظ كالمعتاد، ثم تظهر لك قائمة بما غيّرته، ولا يُحفظ في ملف CSV إلا ما في هذه القائمة. وما عدا ذلك يبقى كما هو، حرفًا بحرف.

**[تنزيل nomangle.exe](https://github.com/OWNER/nomangle/releases/latest/download/nomangle.exe)** لنظامي Windows 10 و11. ملف واحد، مجاني، ولا يحتاج إلى تثبيت. ويلزم أن يكون على الجهاز إكسل أو LibreOffice.

<!-- REPEAT 8: write the exact words of an Arabic Windows here, when somebody has seen them -->

> الملف غير موقّع رقميًا حتى الآن، ولذلك قد يعرض Windows تحذيرًا عند أول تشغيل. افتح المعلومات الإضافية في نافذة التحذير، ثم اختر التشغيل. ويمكنك قبل ذلك [التحقق من الملف](#التحقق-من-الملف).

## تغيير سعر واحد

في [القائمة التجريبية](sample/sample-products-ar.csv) لمتجر غير حقيقي 31 سطرًا. غيّرنا فيها سعر منتج واحد من 13.50 إلى 14.

**مع NoMangle يختلف سطر واحد من الملف. ومع إكسل وحده تختلف الأسطر كلها، وعددها 31**، وتتغيّر 120 خلية أخرى على الأقل من تلقاء نفسها. وهذا ما يحدث للمنتج الذي تغيّر سعره:

<!-- REPEAT 2: both columns with nomangle.exe 1.0 and a real Excel for Windows; then write its version and the date under the table -->

| | في الملف | مع NoMangle | مع إكسل وحده |
|---|---|---|---|
| الرمز | <code dir="ltr">"0104"</code> | <code dir="ltr">"0104"</code> | <code dir="ltr">104</code> |
| الاسم | "قهوة بالهيل 250 جم" | "قهوة بالهيل 250 جم" | قهوة بالهيل 250 جم |
| الباركود | <code dir="ltr">"2000000001041"</code> | <code dir="ltr">"2000000001041"</code> | <code dir="ltr">2E+12</code> |
| **السعر** | <code dir="ltr">"13.50"</code> | **<code dir="ltr">"14.00"</code>** | <code dir="ltr">14</code> |
| جوال المورّد | <code dir="ltr">"07700900109"</code> | <code dir="ltr">"07700900109"</code> | <code dir="ltr">7700900109</code> |
| نهايات الأسطر | LF | LF | CRLF |

اطّلع على الملفين: [مع NoMangle](compare/with-nomangle-ar.csv)، و[مع إكسل وحده](compare/excel-alone-ar.calculated.csv). العمود الأخير محسوب لإكسل بإعداداته المعتادة ومنطقة الولايات المتحدة، وفق ما تكتبه Microsoft عن [الأصفار والأرقام الطويلة](https://support.microsoft.com/en-us/office/keeping-leading-zeros-and-large-numbers-1bf7b935-36e1-4985-842f-5dfa51f85fe7)، و[التواريخ](https://support.microsoft.com/en-us/office/stop-automatically-changing-numbers-to-dates-452bd2db-cc96-47d1-81e4-72cec11c4ed8)، و[ما يُكتب في ملف CSV](https://support.microsoft.com/en-us/excel/excel-formatting-and-features-that-are-not-transferred-to-other-file-formats). جرّب بنفسك: افتح القائمة التجريبية بالنقر المزدوج، واكتب 14 في الخلية E5، ثم احفظ، وانظر إلى الملف في المفكرة.

## ماذا يقدّم لك

### كل تغيير أمامك قبل حفظه

<!-- REPEAT 3: this and the next two pictures from nomangle-pictures.exe, the same file names. No dark windows in 1.0? Then only the light ones, and no "dark" in the list of tests -->
<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/pictures/changed-300-ar-dark.png"><img src="docs/pictures/changed-300-ar-light.png" width="720" alt="نافذة فيها 300 سعر تغيّر. في أولها، تحت «راجع هذه أولًا»: سعر تضاعف 100 مرة، وسعر أصبح فارغًا، وسعر أصبح 0."></picture></p>

في أول القائمة ما يبدو خطأً: سعر تضاعف 100 مرة، أو خلية أصبحت فارغة، أو رمز مكرر، أو تغيير في صف مخفي. ويلخّص سطر واحد البقية: ارتفع 298 سعرًا، معظمها بنسبة 5 بالمئة. ولا يُحفظ شيء في ملف CSV قبل موافقتك. وإن كنت تثق بملف معيّن، فيمكنك إيقاف هذه النافذة، ولن تظهر بعدها إلا إذا كان شيء ما غير واضح.

### يسأل ولا يخمّن

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/pictures/ask-ar-dark.png"><img src="docs/pictures/ask-ar-light.png" width="500" alt="سؤال: حوّل إكسل هذا الرقم إلى تاريخ. والأجوبة: إبقاء 14.00، أو اعتماد التاريخ، أو إعادة كتابة القيمة في إكسل."></picture></p>

اكتب <code dir="ltr">14-5</code> في عمود السعر، فيحوّلها إكسل إلى تاريخ. ينتبه NoMangle لذلك ويسألك، وتبقى القيمة القديمة في الملف حتى تقرّر.

### ترتيبك أنت، أو ترتيب الملف

<!-- REPEAT 9: this part stays only when it is in version 1.0 and has a test -->

رتّب القائمة وصفِّها في إكسل كما تريد. تبقى صفوف ملف CSV في أماكنها، إلا إذا أردت حفظ الترتيب الجديد أيضًا. وهذا مهم للمتاجر الإلكترونية: تنبّه Shopify [في دليلها](https://help.shopify.com/en/manual/products/import-export/export-products) إلى أن ترتيب ملف المنتجات قد يفصل المنتج عن خياراته أو صوره.

### القائمة كما تركتها

<!-- REPEAT 9: this part stays only when it is in version 1.0 and has a test -->

لا يستطيع ملف CSV أن يحفظ عرض الأعمدة. يتذكّره NoMangle عنك، مع الأعمدة المخفية والصف الأول المثبّت، ويعرض الملف بالشكل نفسه في المرة القادمة.

### يمكنك التراجع دائمًا

قبل كل حفظ يحتفظ NoMangle بالملف القديم، ويقرأ النسخة للتأكد من سلامتها. يمكنك استعادة أي من آخر 20 نسخة أو النسخة الأولى نفسها، والتراجع عن هذه الخطوة أيضًا. والنسخ محفوظة في مجلد واحد على جهازك، ويمكنك حذفها لكل ملف على حدة.

### ما كان إكسل سيغيّره في ملفك

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/pictures/damage-ar-dark.png"><img src="docs/pictures/damage-ar-light.png" width="680" alt="قائمة لملف واحد: تضيع الأصفار من أول الرقم في 614 خلية، ومن آخره في 402، وتفقد الأرقام الطويلة خاناتها الأخيرة في 230، وتتحوّل الرموز إلى تواريخ في 31، وإلى أرقام بصيغة علمية في 7."></picture></p>

لكل ملف CSV ترى كم خلية على الأقل كانت ستتغيّر من تلقاء نفسها، وما هي. والعدد محسوب وفق ما تكتبه Microsoft عن إكسل، ولا يُحسب ما ليس مؤكدًا.

ولا يقتصر الأمر على المتاجر. وجدت [دراسة نُشرت عام 2016](https://doi.org/10.1186/s13059-016-1044-7) أن أسماء جينات تحوّلت إلى تواريخ أو أرقام في نحو خُمس الأبحاث التي أُرفقت بها قوائم جينات بصيغة إكسل، وأُعطيت بعض الجينات [أسماء جديدة](https://blog.genenames.org/newsletters/2020/08/28/Summer_newsletter/) لهذا السبب. جرّب ذلك على [قائمة جينات](sample/sample-genes.csv).

### بالعربية والإنجليزية

كل النوافذ باللغتين، وبالاتجاه الصحيح لكل لغة. وإذا كانت عناوين الأعمدة بالعربية، تبدأ ورقة إكسل من اليمين. والملفات المكتوبة بترميز Windows العربي القديم (Windows-1256) تُقرأ وتُحفظ بالترميز نفسه.

## كيف يعمل

1. يقرأ NoMangle ملف CSV، ويُنشئ منه ملف إكسل في مجلد خاص به. تصبح الرموز والباركود وأرقام الجوال نصًا، وتبقى الأسعار والكميات أرقامًا، فتعمل المجاميع والتصفية.
2. تعمل أنت في ملف إكسل هذا، وينتظر NoMangle حتى تحفظ.
3. يقارن كل خلية بالقيمة التي وضعها فيها. **لا يُستخدم النص القديم للخلية إلا إذا كانت القيمة في ملف إكسل هي نفسها تمامًا.** وما عدا ذلك فهو تغيير منك، أو سؤال لك.
4. بعد موافقتك يحتفظ بالملف القديم، ويكتب الجديد بجانبه، ثم يستبدله به في خطوة واحدة، ويقرأ النتيجة مرة أخرى.

## ما الذي يغيّره في جهازك

<!-- REPEAT 4: compare with the finished program; tests/windows/first_start.py prints the entries -->

| ماذا | أين | كيف يُزال |
|---|---|---|
| مجلد واحد، فيه ملفات إكسل التي تعمل عليها والنسخ السابقة من ملفات CSV | <code dir="ltr">%USERPROFILE%\\NoMangle</code> | تحذفه بنفسك |
| مدخل واحد ضمن «فتح باستخدام»، لحسابك فقط، ويمكنك إلغاء اختياره عند أول تشغيل | في <code dir="ltr">HKEY_CURRENT_USER\\Software</code>: المفاتيح <code dir="ltr">Classes\\NoMangle.csv</code> و<code dir="ltr">Classes\\Applications\\nomangle.exe</code> و<code dir="ltr">NoMangle</code>، وقيمة واحدة في كل من <code dir="ltr">Classes\\.csv\\OpenWithProgids</code> و<code dir="ltr">RegisteredApplications</code> | <code dir="ltr">nomangle remove</code> |
| أثناء الحفظ فقط: ملف ثانٍ بجانب ملف CSV | مجلد ملف CSV | يختفي من تلقاء نفسه |

## ما لا يفعله أبدًا

- لا يحفظ شيئًا قبل أن يحتفظ بنسخة من الملف القديم.
- لا يحفظ قيمة غير واضحة، بل يسألك عنها.
- لا يمحو تعديلات غيرك. وإذا تغيّر ملف CSV في هذه الأثناء، تبقى النسختان.
- لا يفتح نصف ملف.
- لا يتصل بالإنترنت: لا حساب، ولا إحصاءات، ولا بحث عن تحديثات.
- لا يضيف شيئًا إلى إكسل: لا وظائف إضافية، ولا وحدات ماكرو.
- لا يغيّر البرنامج الذي يفتح ملفات CSV بالنقر المزدوج.
- لا يطلب صلاحيات المسؤول.
- لا يبقى يعمل بعد أن تنتهي.

يقرأ [أحد الاختبارات](tests/windows/exe.py) وظائف Windows التي يستخدمها <code dir="ltr">nomangle.exe</code> بعد اكتماله. فإن كانت فيها وظيفة للاتصال بالشبكة أو للتدخل في برامج أخرى، فلا يصدر البرنامج.

## ما لا يستطيعه

- تنتهي ورقة إكسل عند 1,048,576 صفًا و16,384 عمودًا. ولا يُفتح ملف CSV أطول من ذلك، ولا ملف يزيد حجمه على 256 ميجابايت.
- لا يحمل ملف CSV إلا القيم. تبقى الألوان والورقة الثانية والمعادلات في ملف إكسل، ويُحفظ في ملف CSV ناتج المعادلة.
- لا يُفتح ملف فيه علامة اقتباس ناقصة. وسترى السطر لتصحّحه.
- يضيف خطوة قصيرة إلى عملك، ولا يجعل إكسل أسرع.
- بعض الأخطاء لا يستطيع أي برنامج اكتشافها، لأن إكسل لا يحفظ ما كتبته بل ما فهمه منه. في سعر بخانتين عشريتين تصبح <code dir="ltr">12:00</code> هي <code dir="ltr">0.50</code>، وتصبح <code dir="ltr">5%</code> هي <code dir="ltr">0.05</code>. والرقم الجديد <code dir="ltr">0123</code> يفقد صفره في عمود من الأرقام العادية. والسعر 15.30 المكتوب بدل 13.50 يبدو مثل أي سعر آخر. وكل ذلك تراه في القائمة قبل حفظ أي شيء.
- يعمل الإصدار الأول على Windows فقط.

## جُرّب مع

<!-- REPEAT 5: this table, with the finished program. Name only what was really tested -->

| البرنامج | التاريخ | ما الذي جُرّب | النتيجة |
|---|---|---|---|
| إكسل 16.118.1 لأجهزة Mac | 24 ديسمبر 2026 | طريقة العمل نفسها، بنسخة أولى مكتوبة بلغة Python: خمسة ملفات و152 خطوة | صحّت الخطوات كلها |
| إكسل على Windows | | لم يُجرَّب بعد | |
| المجلدات التي يزامنها OneDrive | | لم تُجرَّب بعد | |

وهكذا يُختبر البرنامج:

<!-- REPEAT 6: only tests that exist and are green; add the number of tests and of random files -->

- ما حفظه إكسل فعلًا جزء من الاختبارات، ومعه ملف CSV وقائمة التغييرات اللذان يجب أن ينتجا عنه.
- تُجرى تغييرات عشوائية على ملفات عشوائية، ويجب أن تطابق النتيجة نسخة بسيطة من الجدول حُسبت بطريقة أخرى.
- يحفظ برنامج صغير الملفات بالطرق التي يحفظ بها إكسل بينما يقرؤها NoMangle، ويجب ألا يظهر لإكسل أي خطأ بسبب ذلك.
- تُلتقط صورة لكل نافذة باللغتين، بالمظهر الفاتح والداكن، ويجب أن يظهر كل نص كاملًا.

## طرق أخرى

| الطريقة | تناسب | لكن |
|---|---|---|
| النقر المزدوج على الملف لفتحه في إكسل | نظرة سريعة | يُكتب الملف كله من جديد عند الحفظ. ويمكن في Microsoft 365 وExcel 2024 [إيقاف بعض التحويلات](https://support.microsoft.com/ar-sa/excel/set-automatic-data-conversions)، لكن علامات الاقتباس تُحذف رغم ذلك |
| استيراد الملف في إكسل من علامة التبويب «بيانات» | القراءة: يمكن جعل كل عمود نصًا | يُكتب الملف كله من جديد عند حفظه بصيغة CSV |
| برنامج LibreOffice Calc | مجاني، ويسأل عند الفتح عن الترميز والفاصل و[نوع كل عمود](https://help.libreoffice.org/latest/en-US/text/shared/00/00000208.html) | تختار ذلك من جديد لكل ملف، ويُكتب الملف كله من جديد عند الحفظ |
| جداول بيانات Google | العمل المشترك | يخرج الملف من جهازك، وما تنزّله ملف جديد |
| إضافة لبرنامج VS Code، مثل [CSV](https://marketplace.visualstudio.com/items?itemName=ReprEng.csv) التي تذكر أنها تحافظ على علامات الاقتباس ونهايات الأسطر | المبرمجون | ليست إكسل |
| الإصلاح بعد وقوع الضرر، مثل [csvscar](https://github.com/hassaanop-commits/csvscar) أو [Unmangle](https://github.com/Vineet-Tripathi21/Unmangle) | ملف تضرّر فعلًا | الخانات التي ضاعت لم تعد في الملف |

هذه المعلومات من صفحات هذه البرامج، قُرئت في 25 ديسمبر 2026، ولم تُجرَّب البرامج لأجل هذا الجدول.

## لمشاريع Git

يغيّر زميلك سعرًا واحدًا من ملفات مشروعك في إكسل. مع NoMangle يعرض <code dir="ltr">git diff</code> سطرًا واحدًا:

</div>

```diff
-"0104","Cardamom coffee 250 g","250 g","2000000001041","13.50","120","07700900109"
+"0104","Cardamom coffee 250 g","250 g","2000000001041","14.00","120","07700900109"
```

<div dir="rtl">

ويعرض الأمر <code dir="ltr">check</code> ما كان إكسل وحده سيغيّره في الملف، وهو يقرأ فقط ولا يكتب شيئًا:

</div>

<!-- REPEAT 7: the real output -->

```
> nomangle check sample-products.csv
sample-products.csv: 31 rows, 7 columns, UTF-8, comma, every value in quotation marks, line ends LF
sample-products.csv: Excel alone would change at least 121 cells
Zeros in front are lost: 59, for example 0101 -> 101 (row 2, column SKU)
Zeros at the end are lost: 28, for example 32.00 -> 32 (row 2, column Price)
Long numbers lose their last digits: 30, for example 2000000001010 -> 2E+12 (row 2, column Barcode)
Codes become dates: 3, for example 1-2 -> 2-Jan (row 4, column Size)
Codes become powers of ten: 1, for example 11E2 -> 1.10E+03 (row 31, column SKU)
Quotation marks are removed: "0101" -> 0101
The line ends change: LF -> CRLF
Nothing was written. Open the file with “nomangle sample-products.csv”, and none of this happens.
```

<div dir="rtl">

| الأمر | ما يفعله |
|---|---|
| <code dir="ltr">nomangle FILE.csv</code> | فتح الملف في إكسل |
| <code dir="ltr">nomangle check FILE.csv</code> | عرض ما يغيّره إكسل وحده |
| <code dir="ltr">nomangle undo FILE.csv</code> | استعادة النسخة التي سبقت آخر حفظ، ومع <code dir="ltr">--list</code> تظهر كل النسخ |
| <code dir="ltr">nomangle remove</code> | حذف المدخل من «فتح باستخدام» مع الإعدادات |

مخرجات الأوامر بالإنجليزية لأن بعض نوافذ الأوامر تعكس ترتيب الحروف العربية. أضف <code dir="ltr">--lang ar</code> لتظهر بالعربية. ورمز الخروج 0 يعني أن الأمر تم، و2 يعني أنه لم يكن ممكنًا ولم يُمس الملف.

## التحقق من الملف

يُبنى كل إصدار على GitHub من المصدر المنشور في هذه الصفحة. وبجانب ملف التنزيل تجد <code dir="ltr">SHA256SUMS.txt</code> وفيه بصمة الملف. ويعرض هذا الأمر في PowerShell بصمة الملف الذي نزّلته:

</div>

```powershell
(Get-FileHash nomangle.exe).Hash
```

<div dir="rtl">

ومن لديه برنامج GitHub لسطر الأوامر، يستطيع التأكد من أن الملف بُني هنا بالأمر <code dir="ltr">gh attestation verify nomangle.exe --repo OWNER/nomangle</code>.

## بناء البرنامج من المصدر

[![حالة البناء](https://github.com/OWNER/nomangle/actions/workflows/build.yml/badge.svg)](https://github.com/OWNER/nomangle/actions/workflows/build.yml)

يلزمك [Rust](https://rustup.rs) على Windows:

</div>

```
cargo test --workspace
cargo build --release --bin nomangle
```

<div dir="rtl">

لا يعتمد الجزء الذي يقرأ الملفات ويقارنها ويكتبها على Windows، ولذلك تعمل اختباراته على Linux وmacOS أيضًا.

## هل حدث خطأ؟

[افتح بلاغًا](https://github.com/OWNER/nomangle/issues/new) واذكر ما كتبته وما ظهر لك. ويُرجى عدم إرفاق ملف فيه أسماء أو أسعار حقيقية، فعشرة أسطر من خيالك تكفي.

## الرخصة

رخصة [MIT](LICENSE). ساعدت أدوات الذكاء الاصطناعي في العمل.

</div>
