// Android implementation of masamune-whisker-activity. whisker-build includes it in the app's settings.gradle.kts as a subproject.

plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
    id("com.google.devtools.ksp") version "2.0.21-1.0.27"
}

android {
    namespace = "net.mathru.whisker.activity"
    compileSdk = 36

    defaultConfig {
        minSdk = 24
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
        // Newer Firebase / Play Services SDKs ship Kotlin 2.3 metadata.
        freeCompilerArgs += "-Xskip-metadata-version-check"
    }

    sourceSets {
        getByName("main") {
            kotlin.srcDirs("android/src/main/kotlin")
            manifest.srcFile("android/src/main/AndroidManifest.xml")
        }
    }
}

ksp {
    arg("whisker.moduleName", "MasamuneWhiskerActivity")
    arg("whisker.crateName", "masamune-whisker-activity")
}

dependencies {
    // Play Services (basement/base) still declares androidx.fragment:fragment:1.1.0,
    // which Google Play Console flags as an outdated SDK. Raise the floor so the
    // resolved version is a reviewed release without adding a direct dependency.
    constraints {
        implementation("androidx.fragment:fragment:1.8.9") {
            because("play-services-basement pins fragment 1.1.0; Google Play requires 1.2.1+")
        }
    }
    implementation("rs.whisker:whisker-module-android:0.1.21")
    ksp("rs.whisker:ksp:0.1.21")
    implementation("androidx.core:core-ktx:1.13.1")
    implementation("androidx.activity:activity-ktx:1.9.3")
    // Activity Recognition Transition API.
    implementation("com.google.android.gms:play-services-location:21.4.0")
}
