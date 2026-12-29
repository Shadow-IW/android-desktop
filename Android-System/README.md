# WindowBridge Android system source

## البناء على جهاز Linux سحابي
يوفر build-cloud.sh تنزيل مصدر Android 17 وبناء مكتبة Rust ثم بناء منتج المشروع. يحتاج الجهاز إلى Repo وRust وAndroid NDK لنظام Linux وأدوات بناء AOSP. توصي Google بمساحة 400 غيغابايت وذاكرة 64 غيغابايت للبناء الكامل.

بعد رفع مجلد المشروع إلى جهاز البناء وتجهيز الأدوات، اضبط ANDROID_NDK_HOME ثم شغّل

```bash
bash build-cloud.sh /mnt/build/aosp
```

يستخدم السكربت فرع android17-release عند إنشاء شجرة جديدة. يمكن تحديد WB_SYNC_JOBS وWB_BUILD_JOBS للتحكم في التوازي. يحتاج تنزيل المصدر إلى اتصال بالإنترنت ومساحة كافية على القرص. لم يُنفذ البناء الكامل في بيئة المشروع الحالية.

تعريف منتج تجريبي لنظام Android x86_64، مع واجهة تطبيقات خفيفة ومكتبة Rust مدمجة فيها.

## محتويات المشروع
- device/windowbridge/desktop: تعريف منتج AOSP وواجهة الشاشة الرئيسية ومتصفح WebView بسيط وترجمات عربية وإنجليزية.
- guest-rust: مكتبة Rust لفلترة أسماء التطبيقات في الواجهة عبر JNI.
- build-guest-rust.sh: يبني المكتبة باستخدام Android NDK للمعمارية x86_64.
- build-image.sh: ينسخ التعريف إلى شجرة AOSP موجودة ويبني المنتج.

## متطلبات البناء
تحتاج إلى شجرة AOSP كاملة على Linux وأدوات البناء وRust وAndroid NDK. توصي وثائق AOSP بما لا يقل عن 400 GB مساحة و64 GB RAM للبناء الكامل. المشروع لا يحتوي شجرة AOSP أو صورة نظام مبنية. اختير فرع AOSP main كأساس لتعريف المنتج، وقد يلزم تعديل التعريف عند تغير الفرع.

بعد تجهيز شجرة AOSP وNDK، ثبّت هدف Rust عبر rustup target add x86_64-linux-android ثم اضبط ANDROID_NDK_HOME. شغّل build-guest-rust.sh أولاً ثم build-image.sh مع مسار شجرة AOSP. ينسخ السكربت الملفات إلى device/windowbridge/desktop داخل الشجرة ويشغّل lunch ثم m.

## حدود النسخة
يعتمد تعريف المنتج على sdk_phone64_x86_64 من Goldfish ويستخدم جهاز emu64x. لم يُبن النظام أو يُقلع في هذه البيئة. لم تتحقق بعد إزالة كل التطبيقات الموروثة أو تكامل الشاشة الرئيسية مع التنقل. المتصفح يعتمد على توفر موفر WebView في صورة النظام.

يمكن ضبط WB_LUNCH_TARGET وفق أهداف فرع AOSP المستخدم، وWB_BUILD_JOBS لتحديد عدد مهام البناء. يعيد السكربت استخدام نسخة التعريف المطابقة داخل شجرة AOSP، ويتوقف إذا اختلفت الملفات.

بعد تجهيز صورة كاملة متوافقة مع محاكي Windows، يمكن تمرير مجلد الصورة إلى installer/stage-offline.py في مشروع Android-Desktop باستخدام --image-dir. يجب أن يتضمن system.img وvendor.img وramdisk.img وkernel-ranchu وsource.properties من مجموعة صور متوافقة. لا تكفي صورة system.img وحدها. استخدم --allow-aosp للصور التي لا تتضمن Google Play.

Google Play وخدمات Google ليست جزءاً من AOSP. لا تتضمن هذه الحزمة تلك المكونات أو ترخيص توزيعها. كما أن محرك المحاكاة نفسه ما زال يحتاج Android Emulator أو محركاً متوافقاً. المكتبة Rust جزء من واجهة النظام حالياً، وليست محاكياً للمعالج.

المراجع
- https://source.android.com/docs/setup/start/requirements
- https://source.android.com/docs/setup/build/building
- https://android.googlesource.com/platform/build/+/refs/heads/main/target/product/aosp_x86_64.mk
