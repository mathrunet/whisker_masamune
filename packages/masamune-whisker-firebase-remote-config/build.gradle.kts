// Android implementation of masamune-whisker-firebase-remote-config. whisker-build includes it in the app's settings.gradle.kts as a subproject.

plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
    id("com.google.devtools.ksp") version "2.0.21-1.0.27"
}

android {
    namespace = "net.mathru.whisker.firebase_remote_config"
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
        }
    }
}

ksp {
    arg("whisker.moduleName", "MasamuneWhiskerFirebaseRemoteConfig")
    arg("whisker.crateName", "masamune-whisker-firebase-remote-config")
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
    implementation(platform("com.google.firebase:firebase-bom:34.19.0"))
    implementation("com.google.firebase:firebase-config")
}
