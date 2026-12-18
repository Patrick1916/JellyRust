# libmpv ruft diese Klasse über JNI auf.
-keep class dev.jdtech.mpv.** { *; }
# kotlinx.serialization
-keepattributes *Annotation*, InnerClasses
-keepclassmembers class io.github.patrick1916.jellyrust.api.** {
    *** Companion;
    kotlinx.serialization.KSerializer serializer(...);
}
