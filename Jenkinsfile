// Build de l'image de base Pumpkin (fork Gaspezia). Branches construites : `gaspezia` et `gaspezia-next`.
//   rust   : cargo build --release -p pumpkin --features plugin-v0_2
//   kaniko : image runtime (gaspezia/Dockerfile) -> docker-private-mc/pumpkin:<sha complet>
//            + :gaspezia pour la branche `gaspezia` seulement (`gaspezia-next` ne pousse que le sha)
// Si le build manque de memoire : gaspezia/build-local.sh (a noter dans le journal du pilote).
pipeline {
  agent {
    kubernetes {
      cloud 'k8s'
      defaultContainer 'jnlp'
      yaml '''
apiVersion: v1
kind: Pod
metadata:
  labels:
    app.kubernetes.io/component: jenkins-build
    app.kubernetes.io/part-of: pumpkin-image
spec:
  serviceAccountName: jenkins-agent
  # Nœud de build dédié (taint pool=ci) : c'est le seul à avoir ~10 Gi libres.
  nodeSelector:
    pool: ci
  tolerations:
    - { key: pool, operator: Equal, value: ci, effect: NoSchedule }
  containers:
    - name: jnlp
      image: nexus.gaspezia.lan/docker-private/jenkins-inbound-agent:gaspezia
      resources:
        # git fetch of the full fork peaks at ~460 MB RSS next to the agent JVM: 512Mi OOM-killed the
        # jnlp container during checkout (ClosedChannelException, builds #32-#37, 2026-11-21).
        requests: { cpu: "200m", memory: "512Mi" }
        limits:   { cpu: "2", memory: "1536Mi" }
    - name: rust
      image: nexus.gaspezia.lan/docker-all/rust:1.98-trixie
      command: ["sleep", "infinity"]
      tty: true
      env:
        # Cache cargo persistant (PVC pumpkin-cargo-cache, gaspezia-stacks) : les dependances du registre ne sont
        # plus recompilees a chaque build (Backlogs#353). Cache jetable : s'il manque, le build repart a froid.
        - { name: CARGO_HOME, value: /cache/cargo }
      volumeMounts:
        - { name: cargo-cache, mountPath: /cache }
      resources:
        # Mesure 2026-11-10 : lien final (LTO fat) = 9,9 Go de RSS pour un seul processus. A 8Gi : OOMKilled (builds #2 a #4).
        # 2026-12-07 : apres la MAJ upstream le lien monte a 13,1 Go (OOMKilled a 12Gi). requests = limits (QoS garanti) :
        # la memoire est reservee, aucun pod voisin n'est tue.
        # 2026-12-13 (thin LTO, Backlogs#353) : pic mesure 10,31 Gio (#68) et 9,94 Gio (#69) -> 14 Gi = pic + 30 %.
        # CPU 4/8 (Backlogs#353) : noeud pool=ci = 16 CPU allouables, quasi vide hors builds ; thin LTO + 16 codegen-units se parallelisent.
        requests: { cpu: "4", memory: "14Gi", ephemeral-storage: "10Gi" }
        limits:   { cpu: "8", memory: "14Gi", ephemeral-storage: "16Gi" }
    - name: kaniko
      image: gcr.io/kaniko-project/executor:debug
      command: ["/busybox/cat"]
      tty: true
      resources:
        requests: { cpu: "500m", memory: "1Gi", ephemeral-storage: "4Gi" }
        limits:   { cpu: "2", memory: "4Gi", ephemeral-storage: "8Gi" }
      volumeMounts:
        - { name: nexus-docker-config, mountPath: /kaniko/.docker }
        - { name: gaspezia-ca, mountPath: /kaniko/ssl/certs/additional-ca-cert-bundle.crt, subPath: ca.crt }
  volumes:
    - name: cargo-cache
      persistentVolumeClaim: { claimName: pumpkin-cargo-cache }
    - name: nexus-docker-config
      secret: { secretName: nexus-ci, items: [{ key: .dockerconfigjson, path: config.json }] }
    - name: gaspezia-ca
      configMap: { name: gaspezia-ca, items: [{ key: ca.crt, path: ca.crt }] }
'''
    }
  }

  options { timestamps(); disableConcurrentBuilds() }

  environment {
    DOCKER_REGISTRY        = 'nexus.gaspezia.lan/docker-private-mc'
    DISCORD_CREDENTIALS_ID = 'discord-webhook'
  }

  stages {
    stage('Compiler') {
      when { anyOf { branch 'gaspezia'; branch 'gaspezia-next' } }
      steps {
        container('rust') {
          // Un repertoire target par branche (gaspezia / gaspezia-next sont deux jobs distincts qui peuvent
          // tourner en meme temps sur le meme PVC : cargo serialise sur ses verrous, mais les cibles restent separees).
          // Garde-fou : au-dela de 75 % d'occupation du volume, la cible de la branche est videe (cache jetable).
          sh '''
            set -eu
            export CARGO_TARGET_DIR=/cache/target/$(echo "$BRANCH_NAME" | tr '/' '_')
            # local-path n'applique pas le quota du PVC (40 Gi) : on mesure l'occupation reelle avec du.
            USED_MB=$(du -sm /cache | cut -f1); QUOTA_MB=40960
            echo "Occupation du cache cargo : ${USED_MB} Mo sur ${QUOTA_MB} Mo ($((USED_MB * 100 / QUOTA_MB)) %)"
            if [ $((USED_MB * 100 / QUOTA_MB)) -gt 75 ]; then echo "> 75 % : nettoyage de $CARGO_TARGET_DIR"; rm -rf "$CARGO_TARGET_DIR"; fi
            cargo build --release -p pumpkin --features plugin-v0_2
            mkdir -p target/release
            cp "$CARGO_TARGET_DIR/release/pumpkin" target/release/pumpkin
            ls -l target/release/pumpkin
            du -sh /cache/target /cache/cargo
            echo "Occupation apres build : $(du -sm /cache | cut -f1) Mo sur 40960 Mo"
          '''
        }
      }
    }

    stage('Image (Kaniko)') {
      when { anyOf { branch 'gaspezia'; branch 'gaspezia-next' } }
      steps {
        script {
          env.GIT_SHA = sh(script: 'git rev-parse HEAD', returnStdout: true).trim()
          env.IMAGE_SHA    = "${DOCKER_REGISTRY}/pumpkin:${env.GIT_SHA}"
          // `:gaspezia` is what the runtime images build on: only the `gaspezia` branch may move it.
          def stable = (env.BRANCH_NAME == 'gaspezia') ? "--destination ${DOCKER_REGISTRY}/pumpkin:gaspezia" : ''
          sh 'rm -rf build-context && mkdir build-context && cp target/release/pumpkin gaspezia/Dockerfile build-context/'
          container('kaniko') {
            sh """
              /kaniko/executor \\
                --context dir://\$(pwd)/build-context \\
                --dockerfile build-context/Dockerfile \\
                --destination ${env.IMAGE_SHA} ${stable}
            """
          }
        }
      }
    }
  }

  post {
    always {
      script {
        def result = currentBuild.currentResult
        def lines  = ["**Branch:** ${env.BRANCH_NAME}"]
        if (env.IMAGE_SHA) { lines << "**Image:** `${env.IMAGE_SHA}`" }
        def icon  = (result == 'SUCCESS') ? '✅' : '❌'
        def color = (result == 'SUCCESS') ? 3066993 : 15158332
        def payload = groovy.json.JsonOutput.toJson([embeds: [[
          title: "${icon} pumpkin (fork) — ${result}",
          description: lines.join("\n"), url: env.BUILD_URL, color: color,
          footer: [text: "Pipeline Notification"]]]])
        writeFile file: 'discord-payload.json', text: payload
        catchError(buildResult: 'UNSTABLE', stageResult: 'UNSTABLE') {
          withCredentials([string(credentialsId: env.DISCORD_CREDENTIALS_ID, variable: 'DISCORD_WEBHOOK')]) {
            sh '''
              set -eu
              curl --fail --silent --show-error --max-time 30 \
                -H "Content-Type: application/json" \
                --data-binary @discord-payload.json "$DISCORD_WEBHOOK"
            '''
          }
        }
        cleanWs()
      }
    }
  }
}
