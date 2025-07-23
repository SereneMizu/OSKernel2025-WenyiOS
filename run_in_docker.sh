#!/bin/bash
if [[ -z "$@" ]]
then
        cmd="/bin/bash"
else
        cmd="/bin/bash -c $@"
fi

sudo docker run --rm -it --privileged -w /work -v $(pwd):/work docker.educg.net/cg/os-contest:20250714  sh -c "mkdir -p /work && exec $cmd"
