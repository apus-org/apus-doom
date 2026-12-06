*** Settings ***
Library             OperatingSystem
Test Timeout        45 minutes

*** Variables ***
${APUS_RENODE}      ${CURDIR}/../../../../apus-renode
${FIRMWARE}         ${EMPTY}
${IMAGE}            ${CURDIR}/../../../target/nor.img
${NOR_FLASH}        0x90000000
${HASH_FILE}        ${OUTPUT DIR}/hash.txt
${SECONDS}          10
${MAX_CHUNKS}       30
${MAX_STALLS}       3

*** Keywords ***
Read Symbol
    [Arguments]                 ${symbol}
    ${address}=                 Execute Command    sysbus GetSymbolAddress "${symbol}"
    ${value}=                   Execute Command    sysbus ReadDoubleWord ${address.strip()}
    RETURN                      ${{int($value.strip(), 0)}}

Read Byte Symbol
    [Arguments]                 ${symbol}
    ${address}=                 Execute Command    sysbus GetSymbolAddress "${symbol}"
    ${value}=                   Execute Command    sysbus ReadByte ${address.strip()}
    RETURN                      ${{int($value.strip(), 0)}}

*** Test Cases ***
Regression Run Should Finish
    Should Not Be Empty         ${FIRMWARE}    the board run's binary goes in --variable FIRMWARE:<path>
    Execute Command             $bin=@${FIRMWARE}
    Execute Command             include @${APUS_RENODE}/scripts/apus.resc
    Execute Command             machine LoadPlatformDescription @${CURDIR}/nor.repl
    Execute Command             sysbus LoadBinary @${IMAGE} ${NOR_FLASH}
    ${steps}=                   Set Variable    -1
    ${stalls}=                  Set Variable    0
    FOR    ${_}    IN RANGE    ${MAX_CHUNKS}
        Execute Command         emulation RunFor "${SECONDS}"
        ${done}=                Read Byte Symbol    REGRESSION_DONE
        IF    ${done}    BREAK
        ${now}=                 Read Symbol    REGRESSION_STEPS
        Log To Console          ${now} tics
        ${stalls}=              Set Variable If    ${now} == ${steps}    ${{${stalls} + 1}}    0
        Should Be True          ${stalls} < ${MAX_STALLS}    stuck at ${now} tics
        ${steps}=               Set Variable    ${now}
    END
    Should Be True              ${done}    not finished after ${MAX_CHUNKS} chunks of ${SECONDS} s
    ${drawn}=                   Read Symbol    REGRESSION_HASH
    ${hash}=                    Set Variable    ${{format(${drawn}, '08x')}}
    Log To Console              HASH ${hash}
    Create File                 ${HASH_FILE}    ${hash}
