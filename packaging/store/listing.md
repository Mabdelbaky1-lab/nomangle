# What stands in the Microsoft Store

Each field of the form, ready to copy. The limits are from Microsoft's pages of December 2026, and `python3 packaging/store/check_listing.py` looks whether every text keeps them.

| Field | Value |
|---|---|
| Name | NoMangle |
| Category | Productivity |
| Price | Free |
| Privacy policy | https://github.com/Mabdelbaky1-lab/nomangle/blob/main/PRIVACY.md |
| Website | https://github.com/Mabdelbaky1-lab/nomangle |
| Support | https://github.com/Mabdelbaky1-lab/nomangle/issues |
| Copyright | © 2026 Mohamed Abdelbaky |
| Licence terms | https://github.com/Mabdelbaky1-lab/nomangle/blob/main/LICENSE |
| Minimum hardware | none beyond Windows 10, version 2004. With an ARM processor it needs Windows 11, because Windows 10 runs no x64 programs there |

## English: Short description

```text
Edit a CSV in your own Excel or LibreOffice. Leading zeros, long numbers and codes stay as they are, you see every change before it is written, and nothing else in the file is touched.
```

## English: Description

```text
NoMangle needs Microsoft Excel or LibreOffice on the same PC.

Edit a CSV in Excel. Only your changes go into the file.

With its usual settings, Excel changes a CSV the moment it opens it: the code 0104 becomes 104, the barcode 2000000001041 becomes 2E+12, the size 1-2 becomes a date. Press save, and all of that is in your file.

A CSV is the plain list that a shop, a bank or an accounting program exports. NoMangle opens it in your own Excel with every value as it is. You work and save as always. Then a list shows what you changed, and only that goes back into the CSV. Everything else stays the same, byte for byte.

HOW TO START
Open NoMangle and press "Try it with a sample": that is the price list of an invented shop, and none of your files is touched. From then on, right-click any CSV file and choose "Edit with NoMangle". If the entry is not there yet, sign out of Windows once.

WHAT YOU GET
- Every change before it is written. What looks wrong comes first: a price that is 100 times as high, a cell that is empty now, a code that exists twice.
- Questions instead of guesses. Type 14-5 into a price, and Excel makes a date of it. NoMangle notices and asks.
- A way back. The last 20 versions of each file and the very first one are kept on your PC.
- Your order, or the order of the file. Sort and filter as you like: the rows of the CSV stay where they are, unless you want the new order there too.
- English and Arabic, each in the right direction.

WHAT IT NEVER DOES
It never goes online. There is no account, no advertising and no statistics. It puts nothing into Excel, it does not change which program opens a CSV with a double click, and it does not keep running when your work is done.

WHAT IT CANNOT DO
A CSV holds only values, so colours, formulas and a second sheet stay in the Excel file. A file with more than 1,048,576 rows or 256 MB is not opened. NoMangle adds a short step to your work, and it does not make Excel faster.

NoMangle is free and open source (MIT licence). AI tools helped in the process. The source, the tests and the rules by which it decides: https://github.com/Mabdelbaky1-lab/nomangle

NoMangle is not connected with Microsoft or with The Document Foundation. Excel is a trademark of Microsoft.
```

## English: Product features

```text
Leading zeros, long numbers, codes and dates stay as they stand in the file
A list of your changes before anything is written, with the doubtful ones on top
It asks when Excel has made something else of your typing
The last 20 versions of each file, and the very first one, to bring back
Shows what Excel alone would have changed in your file
Sort and filter in Excel without a new order in the CSV
Remembers the width of the columns, which a CSV cannot store
Reads and writes the encoding of the file, also the old Arabic one of Windows
Works offline: no account, no advertising, no statistics
A command for the terminal: nomangle check FILE.csv
```

## English: Search terms

```text
csv editor
csv spreadsheet
leading zeros
barcode csv
product list
price list
csv arabic
```

## English: What a tester should know

```text
NoMangle needs Microsoft Excel or LibreOffice on the test PC. No account and no file of your own is needed.
1. Open NoMangle and press "Try it with a sample". The price list of an invented shop opens in Excel.
2. Change a price in Excel, for example E5 to 14, and save.
3. A window of NoMangle lists the change. Press "Write 1 change". The CSV now has the new price, and nothing else is different.
4. Close Excel. NoMangle ends by itself.
The entry "Edit with NoMangle" stands in the right-click menu of .csv files. File Explorer may need a restart after the installation before it shows it.
```

## English: Why it needs runFullTrust

```text
NoMangle is an ordinary desktop program. It reads and writes the CSV files that the person chooses, wherever they lie. It keeps the earlier versions in the folder NoMangle in the profile of the person, opens the person's own Excel or LibreOffice, and notices when that program has saved. It asks for no administrator rights and for no other capability.
```

## Arabic: Short description

```text
عدّل ملف CSV في إكسل أو LibreOffice على جهازك. تبقى الأصفار والأرقام الطويلة والرموز كما هي، وترى كل تغيير قبل حفظه، ولا يُمس أي شيء آخر في الملف.
```

## Arabic: Description

```text
يحتاج NoMangle إلى برنامج Microsoft Excel أو LibreOffice على الجهاز نفسه.

عدّل ملف CSV في إكسل، ولن يتغيّر فيه إلا ما غيّرته أنت.

بإعداداته المعتادة، يغيّر إكسل ملف CSV بمجرد فتحه: الرمز 0104 يصبح 104، والباركود 2000000001041 يصبح 2E+12، والمقاس 1-2 يصبح تاريخًا، وقد تتحوّل الحروف العربية إلى رموز غريبة. ثم تضغط «حفظ»، فيدخل ذلك كله إلى ملفك.

ملف CSV هو القائمة البسيطة التي يصدّرها متجرك أو برنامج المحاسبة أو البنك. ويفتحه NoMangle في إكسل الموجود على جهازك، وكل قيمة فيه كما هي. تعمل وتحفظ كالمعتاد، ثم تظهر لك قائمة بما غيّرته، ولا يُحفظ في ملف CSV إلا ما في هذه القائمة. وما عدا ذلك يبقى كما هو، حرفًا بحرف.

كيف تبدأ
افتح NoMangle واضغط «تجربة على ملف جاهز»: قائمة أسعار لمتجر غير حقيقي، ولا تُمس ملفاتك. وبعدها انقر بالزر الأيمن على أي ملف CSV واختر «تعديل باستخدام NoMangle». وإن لم يظهر الأمر بعد، فسجّل الخروج من ويندوز مرة واحدة ثم عد.

ماذا يقدّم لك
- كل تغيير أمامك قبل حفظه، وفي أول القائمة ما يبدو خطأً: سعر تضاعف 100 مرة، أو خلية أصبحت فارغة، أو رمز مكرر.
- يسأل ولا يخمّن. اكتب 14-5 في عمود السعر، فيحوّلها إكسل إلى تاريخ. ينتبه NoMangle لذلك ويسألك.
- يمكنك التراجع دائمًا: آخر 20 نسخة من كل ملف والنسخة الأولى نفسها محفوظة على جهازك.
- ترتيبك أنت، أو ترتيب الملف. رتّب القائمة وصفِّها كما تريد: تبقى صفوف ملف CSV في أماكنها، إلا إذا أردت حفظ الترتيب الجديد أيضًا.
- كل النوافذ بالعربية والإنجليزية، وبالاتجاه الصحيح لكل لغة.

ما لا يفعله أبدًا
لا يتصل بالإنترنت: لا حساب، ولا إعلانات، ولا إحصاءات. ولا يضيف شيئًا إلى إكسل، ولا يغيّر البرنامج الذي يفتح ملفات CSV بالنقر المزدوج، ولا يبقى يعمل بعد أن تنتهي.

ما لا يستطيعه
لا يحمل ملف CSV إلا القيم، فتبقى الألوان والمعادلات والورقة الثانية في ملف إكسل. ولا يُفتح ملف فيه أكثر من 1,048,576 صفًا أو يزيد حجمه على 256 ميجابايت. ويضيف NoMangle خطوة قصيرة إلى عملك، ولا يجعل إكسل أسرع.

برنامج NoMangle مجاني ومفتوح المصدر (رخصة MIT). ساعدت أدوات الذكاء الاصطناعي في العمل. تجد الشيفرة المصدرية والاختبارات والقواعد التي يقرّر بها هنا: https://github.com/Mabdelbaky1-lab/nomangle

لا علاقة لبرنامج NoMangle بشركة مايكروسوفت ولا بمؤسسة The Document Foundation. وExcel علامة تجارية لمايكروسوفت.
```

## Arabic: Product features

```text
تبقى الأصفار في أول الرقم والأرقام الطويلة والرموز والتواريخ كما هي في الملف
قائمة بتغييراتك قبل حفظ أي شيء، وفي أولها ما يحتاج إلى مراجعة
يسألك إذا حوّل إكسل ما كتبته إلى شيء آخر
يمكنك استعادة أي من آخر 20 نسخة من كل ملف، أو النسخة الأولى نفسها
يعرض ما كان إكسل سيغيّره في ملفك
رتّب وصفِّ في إكسل دون أن يتغيّر ترتيب ملف CSV
يتذكّر عرض الأعمدة، وهو ما لا يستطيع ملف CSV حفظه
يقرأ الملف ويحفظه بترميزه نفسه، ومنه ترميز ويندوز العربي القديم
يعمل دون إنترنت: لا حساب، ولا إعلانات، ولا إحصاءات
أمر لسطر الأوامر: nomangle check FILE.csv
```

## Arabic: Search terms

```text
ملف CSV
تعديل CSV
جدول بيانات
الأصفار
باركود
قائمة أسعار
منتجات المتجر
```
